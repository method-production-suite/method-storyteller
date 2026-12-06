//! Word documents (`.docx`): a ZIP of XML, read with the archive reader and the XML parser the
//! app already has.
//!
//! The document is read as it reads in Word: tracked insertions are in, tracked deletions are
//! out, and text Word shows in capitals comes in capitals. Text boxes, tables and content
//! controls come in where they stand. Words outside the text come in as script notes, which
//! never print: footnotes, endnotes and comments where they are marked, hidden text where it
//! stands, running headers and footers at the top. Pictures, charts, diagrams and automatic list
//! numbers hold no text of the script and are left out.
//!
//! A file that is damaged, over a limit, protected by a password, or made of other documents is
//! refused whole: every member read is checked against its size and checksum, and the XML must
//! be complete.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use quick_xml::XmlVersion;
use quick_xml::events::{BytesStart, Event};
use storyteller_core::inline::{Run, Style};
use storyteller_core::{ArchiveEntry, CoreError, ElementKind, MAX_ELEMENTS, MAX_INPUT_BYTES, Script, decode_text};

use super::{Block, Para, add_lines, script};
use crate::container;
use crate::files::FileError;

/// Deepest element nesting accepted.
const MAX_DEPTH: usize = 256;
/// The longest chain of styles based on styles followed.
const MAX_BASED_ON: usize = 32;
/// The longest id or style name taken: Word's own stop at 253 characters.
const MAX_ID: usize = 255;
/// The most pieces of text read from one part.
const MAX_PIECES: usize = 1_000_000;
/// A tab stop and a typed space, in twips: how far a line pushed over with them is indented.
const TAB: i32 = 720;
const SPACE: i32 = 144;

type Attributes = Vec<(String, String)>;

/// Read a Word document as a script.
pub fn from_docx(bytes: &[u8]) -> Result<Script, FileError> {
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(CoreError::TooLarge.into());
    }
    // A protected .docx is not a ZIP but an encrypted file inside Word's older container.
    if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
        return Err(refused("it has a password, or was saved by an older Word; save it from Word as .docx with no password"));
    }
    if !container::is_zip(bytes) {
        return Err(refused("it is not a Word document"));
    }
    let archive = Archive(container::read_members(bytes).map_err(FileError::Archive)?);
    let root = archive.relations("")?;
    let main = root.iter().find(|r| r.kind == "officeDocument").map(|r| r.target.clone()).ok_or_else(|| refused("it is not a Word document"))?;
    let relations = archive.relations(&main)?;
    let part = |kind: &str| relations.iter().find(|r| r.kind == kind).map(|r| archive.text(&r.target)).transpose();

    let styles = part("styles")?.map(|xml| read_styles(&xml)).transpose()?.unwrap_or_default();
    let mut notes = BTreeMap::new();
    for (kind, item) in [("footnotes", "footnote"), ("endnotes", "endnote"), ("comments", "comment")] {
        if let Some(xml) = part(kind)? {
            for para in read_part(&xml, &mut BTreeMap::new())?.paras {
                let words = para.words();
                if let Some(id) = para.item.filter(|_| !words.is_empty()) {
                    let text: &mut String = notes.entry((item, id)).or_default();
                    if !text.is_empty() {
                        text.push(' ');
                    }
                    text.push_str(&words);
                }
            }
        }
    }
    let mut running = BTreeSet::new();
    for (kind, label) in [("header", "Header"), ("footer", "Footer")] {
        let mut seen = BTreeSet::new();
        // Each part once, however many times it is named.
        for relation in relations.iter().filter(|r| r.kind == kind && seen.insert(r.target.to_ascii_lowercase())) {
            let words: Vec<String> = read_part(&archive.text(&relation.target)?, &mut BTreeMap::new())?.paras.iter().map(ReadPara::words).collect();
            let words = words.join(" ");
            // A page number alone is not words.
            if words.chars().any(char::is_alphabetic) {
                running.insert(format!("{label}: {}", words.trim()));
            }
        }
    }

    let document = read_part(&archive.text(&main)?, &mut notes)?;
    if document.root != "document" {
        return Err(refused("it is not a Word document"));
    }
    let mut blocks: Vec<Block> = vec![Vec::new()];
    let aside = |blocks: &mut Vec<Block>, text: String| {
        blocks.push(vec![Para { text: storyteller_core::inline::write(&[note(&text)]), kind: Some(ElementKind::Action), ..Para::default() }]);
        blocks.push(Vec::new());
    };
    running.into_iter().for_each(|text| aside(&mut blocks, text));
    for para in document.paras {
        let (lines, shape) = styles.dress(para);
        add_lines(&mut blocks, lines, &shape);
    }
    // Notes nothing in the text points to.
    notes.into_values().for_each(|text| aside(&mut blocks, text));
    Ok(script(blocks)?)
}

fn refused(reason: &str) -> FileError {
    FileError::Archive(reason.to_string())
}

fn damaged(error: impl std::fmt::Display) -> FileError {
    FileError::Format(CoreError::Xml(error.to_string().chars().take(200).collect()))
}

/// A script note holding `text`, its brackets made round so none ends it early.
fn note(text: &str) -> Run {
    let text = text.replace('[', "(").replace(']', ")");
    Run { text: text.split_whitespace().collect::<Vec<_>>().join(" "), style: Style::default(), note: true, revised: None }
}

/// The document's members.
struct Archive(Vec<ArchiveEntry>);

/// Where one part points to another: the last word of the relation's type, and the member.
struct Relation {
    kind: String,
    target: String,
}

impl Archive {
    fn text(&self, name: &str) -> Result<String, FileError> {
        let entry = self.0.iter().find(|e| e.name.eq_ignore_ascii_case(name)).ok_or_else(|| refused("the archive is damaged"))?;
        let bytes = container::inflate(entry).map_err(FileError::Archive)?;
        Ok(decode_text(&bytes)?.to_string())
    }

    /// The parts `part` points to (`""` for the package itself); none when it names none.
    fn relations(&self, part: &str) -> Result<Vec<Relation>, FileError> {
        let (folder, file) = part.rsplit_once('/').unwrap_or(("", part));
        let name = if folder.is_empty() { format!("_rels/{file}.rels") } else { format!("{folder}/_rels/{file}.rels") };
        if !self.0.iter().any(|e| e.name.eq_ignore_ascii_case(&name)) {
            return Ok(Vec::new());
        }
        let mut found = Vec::new();
        walk(&self.text(&name)?, |at, _| {
            if let At::Open(tag, attributes) = at
                && tag == "Relationship"
                && get(attributes, "TargetMode") != Some("External")
                && let (Some(kind), Some(target)) = (get(attributes, "Type"), get(attributes, "Target"))
            {
                let kind = kind.rsplit('/').next().unwrap_or(kind).to_string();
                found.push(Relation { kind, target: resolve(folder, target) });
            }
            Ok(())
        })?;
        Ok(found)
    }
}

/// `target`, as a part in `folder` names it, from the top of the archive.
fn resolve(folder: &str, target: &str) -> String {
    let mut path: Vec<&str> = if target.starts_with('/') { Vec::new() } else { folder.split('/').collect() };
    for step in target.split('/') {
        match step {
            "" | "." => {}
            ".." => drop(path.pop()),
            step => path.push(step),
        }
    }
    path.retain(|step| !step.is_empty());
    path.join("/")
}

/// A place in an XML part.
enum At<'a> {
    Open(&'a str, &'a Attributes),
    Close(&'a str),
    Text(&'a str),
}

/// Walks an XML part from start to end, telling `visit` each element opened and closed and each
/// piece of text, with the names of the elements it is inside (prefixes left out). XML that is
/// damaged, unfinished or too deep is an error.
fn walk(xml: &str, mut visit: impl FnMut(At<'_>, &[String]) -> Result<(), FileError>) -> Result<(), FileError> {
    let mut reader = quick_xml::Reader::from_str(xml);
    let mut stack: Vec<String> = Vec::new();
    let attributes = |start: &BytesStart<'_>| -> Result<Attributes, FileError> {
        let mut out = Vec::new();
        for attribute in start.attributes() {
            let attribute = attribute.map_err(damaged)?;
            let key = attribute.key.as_ref();
            let value = attribute.normalized_value(XmlVersion::Implicit1_0).map_err(damaged)?;
            out.push((key.rsplit(':').next().unwrap_or(key).to_string(), value.into_owned()));
        }
        Ok(out)
    };
    loop {
        match reader.read_event().map_err(damaged)? {
            Event::Start(start) => {
                if stack.len() >= MAX_DEPTH {
                    return Err(damaged("too many elements inside one another"));
                }
                let name = start.local_name().as_ref().to_string();
                visit(At::Open(&name, &attributes(&start)?), &stack)?;
                stack.push(name);
            }
            Event::Empty(start) => {
                let name = start.local_name().as_ref().to_string();
                visit(At::Open(&name, &attributes(&start)?), &stack)?;
                visit(At::Close(&name), &stack)?;
            }
            Event::End(_) => {
                let name = stack.pop().unwrap_or_default();
                visit(At::Close(&name), &stack)?;
            }
            Event::Text(text) => visit(At::Text(&text.xml_content(XmlVersion::Implicit1_0)), &stack)?,
            Event::CData(data) => visit(At::Text(data.as_ref()), &stack)?,
            Event::GeneralRef(reference) => {
                let text = match reference.resolve_char_ref().map_err(damaged)? {
                    Some(c) => c.to_string(),
                    None => quick_xml::escape::resolve_predefined_entity(reference.as_ref()).ok_or_else(|| damaged("an unknown entity"))?.to_string(),
                };
                visit(At::Text(&text), &stack)?;
            }
            Event::DocType(_) => return Err(damaged("a document type, which Word documents never have")),
            Event::Eof if stack.is_empty() => return Ok(()),
            Event::Eof => return Err(damaged("the document stops part way")),
            _ => {}
        }
    }
}

fn get<'a>(attributes: &'a Attributes, name: &str) -> Option<&'a str> {
    attributes.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str())
}

/// An id, shared by everything that names it. A long one is refused: no real document has one,
/// and it would be looked up over and over.
fn id(attributes: &Attributes, name: &str) -> Result<Option<Rc<str>>, FileError> {
    match get(attributes, name) {
        Some(id) if id.len() > MAX_ID => Err(damaged("an id that is too long")),
        id => Ok(id.map(Rc::from)),
    }
}

/// An on-or-off property: on when it is there, unless it says otherwise.
fn on(attributes: &Attributes) -> bool {
    !matches!(get(attributes, "val"), Some("0" | "false" | "off" | "none"))
}

/// A length in twips: a plain number, or one with a unit.
fn twips(value: &str) -> Option<i32> {
    let value = value.trim();
    let (number, scale) = match value.char_indices().rev().nth(1).map(|(at, _)| value.split_at(at)) {
        Some((number, "pt")) => (number, 20.0),
        Some((number, "in")) => (number, 1440.0),
        Some((number, "cm")) => (number, 1440.0 / 2.54),
        Some((number, "mm")) => (number, 1440.0 / 25.4),
        _ => (value, 1.0),
    };
    let length = number.parse::<f64>().ok().filter(|n| n.is_finite())? * scale;
    Some(length.clamp(-100_000.0, 100_000.0) as i32)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Align {
    Left,
    Centre,
    Right,
}

/// The properties that matter here, each as far as it is said.
#[derive(Clone, Debug, Default)]
struct Props {
    left: Option<i32>,
    first: Option<i32>,
    align: Option<Align>,
    outline: Option<u8>,
    bold: Option<bool>,
    italic: Option<bool>,
    underline: Option<bool>,
    caps: Option<bool>,
    hidden: Option<bool>,
}

impl Props {
    /// Takes in one property element.
    fn set(&mut self, tag: &str, attributes: &Attributes) {
        match tag {
            "ind" => {
                self.left = get(attributes, "left").or(get(attributes, "start")).and_then(twips).or(self.left);
                if get(attributes, "hanging").is_some() {
                    self.first = Some(0);
                } else {
                    self.first = get(attributes, "firstLine").and_then(twips).or(self.first);
                }
            }
            "jc" => {
                self.align = Some(match get(attributes, "val") {
                    Some("center") => Align::Centre,
                    Some("right" | "end") => Align::Right,
                    _ => Align::Left,
                });
            }
            "outlineLvl" => self.outline = get(attributes, "val").and_then(|v| v.parse::<u8>().ok()).filter(|level| *level < 9),
            "b" => self.bold = Some(on(attributes)),
            "i" => self.italic = Some(on(attributes)),
            "u" => self.underline = Some(on(attributes)),
            "caps" => self.caps = Some(on(attributes)),
            "vanish" => self.hidden = Some(on(attributes)),
            _ => {}
        }
    }

    /// These, with what they leave unsaid taken from `base`.
    fn over(self, base: &Props) -> Props {
        Props {
            left: self.left.or(base.left),
            first: self.first.or(base.first),
            align: self.align.or(base.align),
            outline: self.outline.or(base.outline),
            bold: self.bold.or(base.bold),
            italic: self.italic.or(base.italic),
            underline: self.underline.or(base.underline),
            caps: self.caps.or(base.caps),
            hidden: self.hidden.or(base.hidden),
        }
    }
}

/// The element type a screenplay template's style names.
fn kind_named(style: &str) -> Option<ElementKind> {
    let name: String = style.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
    Some(match name.as_str() {
        "sceneheading" | "slugline" | "slug" => ElementKind::SceneHeading,
        "action" | "scenedescription" | "stagedirection" => ElementKind::Action,
        "character" | "charactername" | "cue" | "charactercue" => ElementKind::Character,
        "dialogue" | "dialog" => ElementKind::Dialogue,
        "parenthetical" | "parentheses" | "wryly" => ElementKind::Parenthetical,
        "transition" => ElementKind::Transition,
        "shot" => ElementKind::Shot,
        "lyrics" => ElementKind::Lyrics,
        _ => return None,
    })
}

#[derive(Clone, Debug, Default)]
struct RawStyle {
    /// The type its own name gives.
    kind: Option<ElementKind>,
    based_on: Option<Rc<str>>,
    props: Props,
}

/// A style with everything it is based on taken in.
#[derive(Clone, Debug, Default)]
struct DocStyle {
    props: Props,
    kind: Option<ElementKind>,
}

#[derive(Debug, Default)]
struct Styles {
    by_id: HashMap<Rc<str>, DocStyle>,
    /// The style of a paragraph that names none.
    paragraph: Option<Rc<str>>,
    defaults: Props,
}

fn read_styles(xml: &str) -> Result<Styles, FileError> {
    let mut raw: HashMap<Rc<str>, RawStyle> = HashMap::new();
    let mut styles = Styles::default();
    let mut current: Option<(Rc<str>, RawStyle)> = None;
    walk(xml, |at, stack| {
        let parent = stack.last().map(String::as_str).unwrap_or_default();
        let above = stack.iter().rev().nth(1).map(String::as_str).unwrap_or_default();
        match at {
            At::Open("style", attributes) => {
                let id = id(attributes, "styleId")?.unwrap_or_default();
                if get(attributes, "type") == Some("paragraph") && get(attributes, "default").is_some_and(|v| v == "1" || v == "true") {
                    styles.paragraph = Some(id.clone());
                }
                let kind = kind_named(&id);
                current = Some((id, RawStyle { kind, ..RawStyle::default() }));
            }
            At::Close("style") => {
                if let Some((id, style)) = current.take() {
                    raw.insert(id, style);
                }
            }
            At::Open(tag, attributes) => match (&mut current, parent) {
                (Some((_, style)), "style") => match tag {
                    "name" => style.kind = get(attributes, "val").filter(|name| name.len() <= MAX_ID).and_then(kind_named).or(style.kind),
                    "basedOn" => style.based_on = id(attributes, "val")?,
                    _ => {}
                },
                // Not a table style's parts (`tblStylePr`), which have properties of their own.
                (Some((_, style)), "pPr" | "rPr") if above == "style" => style.props.set(tag, attributes),
                (None, "pPr" | "rPr") if matches!(above, "pPrDefault" | "rPrDefault") => styles.defaults.set(tag, attributes),
                _ => {}
            },
            _ => {}
        }
        Ok(())
    })?;
    for id in raw.keys() {
        let mut style = DocStyle::default();
        let mut next = Some(id);
        for _ in 0..MAX_BASED_ON {
            let Some(base) = next.and_then(|id| raw.get(id)) else { break };
            style.props = std::mem::take(&mut style.props).over(&base.props);
            style.kind = style.kind.or(base.kind);
            next = base.based_on.as_ref();
        }
        styles.by_id.insert(id.clone(), style);
    }
    Ok(styles)
}

/// One run of a paragraph: its text, its own properties and its character style.
#[derive(Clone, Debug, Default)]
struct ReadRun {
    text: String,
    props: Props,
    style: Option<Rc<str>>,
    note: bool,
}

/// A paragraph as the document gives it.
#[derive(Clone, Debug, Default)]
struct ReadPara {
    lines: Vec<Vec<ReadRun>>,
    style: Option<Rc<str>>,
    props: Props,
    /// The footnote, endnote or comment it is in, by id.
    item: Option<Rc<str>>,
    /// The properties and style of the run being read.
    run: (Props, Option<Rc<str>>),
    /// The last run in `lines` is the one being read, so more of it goes there.
    same_run: bool,
}

impl ReadPara {
    fn push(&mut self, text: &str) {
        if self.lines.is_empty() {
            self.lines.push(Vec::new());
        }
        let Some(line) = self.lines.last_mut() else { return };
        if self.same_run
            && let Some(last) = line.last_mut()
        {
            last.text.push_str(text);
            return;
        }
        self.same_run = true;
        line.push(ReadRun { text: text.to_string(), props: self.run.0.clone(), style: self.run.1.clone(), note: false });
    }

    fn push_note(&mut self, text: String) {
        self.same_run = false;
        self.push(&text);
        self.same_run = false;
        if let Some(run) = self.lines.last_mut().and_then(|line| line.last_mut()) {
            run.note = true;
        }
    }

    fn is_blank(&self) -> bool {
        self.lines.iter().flatten().all(|run| run.text.trim().is_empty())
    }

    /// Its words alone, on one line.
    fn words(&self) -> String {
        let lines: Vec<String> = self.lines.iter().map(|line| line.iter().map(|run| run.text.as_str()).collect()).collect();
        lines.join(" ").split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

impl Styles {
    /// A paragraph's lines as styled runs, and the layout it is typed by.
    fn dress(&self, para: ReadPara) -> (Vec<Vec<Run>>, Para) {
        let style = para.style.as_ref().filter(|id| self.by_id.contains_key(*id)).or(self.paragraph.as_ref()).and_then(|id| self.by_id.get(id));
        let plain = DocStyle::default();
        let style = style.unwrap_or(&plain);
        let layout = para.props.over(&style.props).over(&self.defaults);
        // A line pushed over with tabs or spaces is as good as indented.
        let typed: String = para.lines.first().into_iter().flatten().filter(|run| !run.note).map(|run| run.text.as_str()).collect();
        let pushed = typed.chars().map_while(|c| match c {
            '\t' => Some(TAB),
            ' ' | '\u{a0}' => Some(SPACE),
            _ => None,
        });
        let pushed = pushed.fold(0i32, i32::saturating_add);
        let shape = Para {
            indent: Some(layout.left.unwrap_or(0).saturating_add(layout.first.unwrap_or(0).max(0)).saturating_add(pushed)),
            centred: layout.align == Some(Align::Centre),
            right: layout.align == Some(Align::Right),
            heading: layout.outline.map(|level| level.saturating_add(1).min(6)),
            kind: style.kind,
            ..Para::default()
        };
        let lines = para.lines.into_iter().map(|line| self.line(line, &style.props)).collect();
        (lines, shape)
    }

    /// A line's runs. Hidden words, which Word does not show, become a note.
    fn line(&self, line: Vec<ReadRun>, paragraph: &Props) -> Vec<Run> {
        let mut out = Vec::new();
        let mut hidden = String::new();
        let reveal = |hidden: &mut String, out: &mut Vec<Run>| {
            let words = std::mem::take(hidden);
            if !words.trim().is_empty() {
                out.push(note(&words));
            }
        };
        for run in line {
            if run.note {
                reveal(&mut hidden, &mut out);
                out.push(note(&run.text));
                continue;
            }
            match self.run(run, paragraph) {
                (run, true) => hidden.push_str(&run.text),
                (run, false) => {
                    reveal(&mut hidden, &mut out);
                    out.push(run);
                }
            }
        }
        reveal(&mut hidden, &mut out);
        out
    }

    /// A run in its style, and whether it is hidden.
    fn run(&self, run: ReadRun, paragraph: &Props) -> (Run, bool) {
        let character = run.style.as_ref().and_then(|id| self.by_id.get(id)).map(|s| s.props.clone()).unwrap_or_default();
        // Bold, italic, capitals and hiding in a character style turn the paragraph style's off.
        let toggled = |own: Option<bool>, character: Option<bool>, paragraph: Option<bool>, default: Option<bool>| {
            own.unwrap_or(default == Some(true) || (character == Some(true)) != (paragraph == Some(true)))
        };
        let of = |pick: fn(&Props) -> Option<bool>| toggled(pick(&run.props), pick(&character), pick(paragraph), pick(&self.defaults));
        let underline = run.props.underline.or(character.underline).or(paragraph.underline).or(self.defaults.underline) == Some(true);
        let style = Style { bold: of(|p| p.bold), italic: of(|p| p.italic), underline };
        let (caps, hidden) = (of(|p| p.caps), of(|p| p.hidden));
        let text = if caps { run.text.to_uppercase() } else { run.text };
        (Run { text, style, note: false, revised: None }, hidden)
    }
}

/// What one part holds.
#[derive(Default)]
struct Part {
    root: String,
    paras: Vec<ReadPara>,
}

impl Part {
    fn add(&mut self, para: ReadPara) -> Result<(), FileError> {
        if para.is_blank() {
            // A blank paragraph only ends a block, so one at a time is enough.
            if self.paras.last().is_some_and(|last| !last.is_blank()) {
                self.paras.push(ReadPara { lines: vec![Vec::new()], ..ReadPara::default() });
            }
            return Ok(());
        }
        if self.paras.len() > MAX_ELEMENTS.saturating_mul(2) {
            return Err(CoreError::TooManyElements.into());
        }
        self.paras.push(para);
        Ok(())
    }
}

/// Text that is not part of the document as it reads: tracked deletions, the place moved text
/// was moved from, the codes behind fields, and records of earlier formatting.
fn passed_over(tag: &str) -> bool {
    matches!(tag, "del" | "delText" | "moveFrom" | "instrText" | "delInstrText") || tag.ends_with("Change")
}

/// Reads the paragraphs of a part, putting each note its text points to where it points, and
/// taking it out of `notes`.
fn read_part(xml: &str, notes: &mut BTreeMap<(&'static str, Rc<str>), String>) -> Result<Part, FileError> {
    let mut part = Part::default();
    // Paragraphs being read: a text box's are inside the one it is anchored to.
    let mut open: Vec<ReadPara> = Vec::new();
    let mut item: Option<Rc<str>> = None;
    let mut pieces = 0usize;
    // How deep the element being passed over is.
    let mut skip: Option<usize> = None;
    // Characters read so far, and how many there were as each choice of contents began.
    let mut read = 0usize;
    let mut choices: Vec<usize> = Vec::new();
    walk(xml, |at, stack| {
        let depth = stack.len();
        let parent = stack.last().map(String::as_str).unwrap_or_default();
        let above = stack.iter().rev().nth(1).map(String::as_str).unwrap_or_default();
        if let Some(from) = skip {
            if matches!(at, At::Close(_)) && depth == from {
                skip = None;
            }
            return Ok(());
        }
        match at {
            At::Open(tag, attributes) => {
                if depth == 0 {
                    part.root = tag.to_string();
                }
                // The same contents written more than one way, for older readers: a later way only
                // when the ones before had no text.
                let another_way = parent == "AlternateContent" && choices.last().is_some_and(|before| read > *before);
                if passed_over(tag) || another_way {
                    skip = Some(depth);
                    return Ok(());
                }
                match tag {
                    "altChunk" | "subDoc" => return Err(refused("part of it is kept in another document; save it from Word as one document")),
                    "AlternateContent" => choices.push(read),
                    "footnote" | "endnote" | "comment" => item = id(attributes, "id")?,
                    "p" => open.push(ReadPara { item: item.clone(), ..ReadPara::default() }),
                    "r" => {
                        if let Some(para) = open.last_mut() {
                            para.run = Default::default();
                            para.same_run = false;
                        }
                    }
                    _ => {}
                }
                let Some(para) = open.last_mut() else { return Ok(()) };
                if parent == "r" {
                    pieces += 1;
                    if pieces > MAX_PIECES {
                        return Err(CoreError::TooManyElements.into());
                    }
                }
                match (tag, parent) {
                    ("pStyle", "pPr") => para.style = id(attributes, "val")?,
                    ("rStyle", "rPr") if above == "r" => para.run.1 = id(attributes, "val")?,
                    (_, "pPr") if above == "p" => para.props.set(tag, attributes),
                    (_, "rPr") if above == "r" => para.run.0.set(tag, attributes),
                    ("tab" | "ptab", "r") => para.push("\t"),
                    ("noBreakHyphen", "r") => para.push("-"),
                    ("br" | "cr", "r") => {
                        if para.lines.is_empty() {
                            para.lines.push(Vec::new());
                        }
                        para.lines.push(Vec::new());
                        para.same_run = false;
                    }
                    ("sym", "r") => {
                        if let Some(symbol) = get(attributes, "char").and_then(|c| u32::from_str_radix(c, 16).ok()).and_then(char::from_u32) {
                            para.push(symbol.encode_utf8(&mut [0; 4]));
                        }
                    }
                    ("footnoteReference", _) | ("endnoteReference", _) | ("commentReference", _) => {
                        let kind = match tag {
                            "footnoteReference" => "footnote",
                            "endnoteReference" => "endnote",
                            _ => "comment",
                        };
                        // Each note once, however often it is pointed to.
                        if let Some(text) = id(attributes, "id")?.and_then(|id| notes.remove(&(kind, id))) {
                            para.push_note(text);
                        }
                    }
                    _ => {}
                }
            }
            At::Close("p") => {
                if let Some(para) = open.pop() {
                    part.add(para)?;
                }
            }
            // A cell ends what is said in it.
            At::Close("tc") => part.add(ReadPara::default())?,
            At::Close("AlternateContent") => drop(choices.pop()),
            At::Close("footnote" | "endnote" | "comment") => item = None,
            At::Close(_) => {}
            At::Text(text) if parent == "t" => {
                read = read.saturating_add(text.len());
                let text = text.replace(['\n', '\r'], " ");
                match open.last_mut() {
                    Some(para) => para.push(&text),
                    None => {
                        let mut para = ReadPara { item: item.clone(), ..ReadPara::default() };
                        para.push(&text);
                        part.add(para)?;
                    }
                }
            }
            At::Text(_) => {}
        }
        Ok(())
    })?;
    Ok(part)
}

#[cfg(test)]
#[path = "docx_tests.rs"]
mod tests;
