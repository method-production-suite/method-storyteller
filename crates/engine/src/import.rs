//! Scripts typed in a word processor or a text editor: RTF (`craft-rtf`), Markdown
//! (`craft-markdown`) and Word documents ([`docx`]), read into paragraphs and typed here as
//! screenplay elements.
//!
//! A paragraph's type comes from its style where that names one (Word), or from its layout where
//! the file has one: a script set up in a word processor indents dialogue, parentheticals and cues by the usual amounts and sets
//! transitions to the right. Without indents it comes from the paragraph's shape, the way
//! Fountain reads plain text: a line starting `INT.` or `EXT.` is a scene heading, an
//! upper-case name followed by more text in the same block is a cue, the text under it is
//! dialogue, a bracketed line in a speech a parenthetical, an upper-case line ending `TO:` a
//! transition. Bold, italic and underline are kept. Nothing writes back to these files.
//!
//! No text is ever left out: a guess can only change a paragraph's type. A file over the size
//! limit, or one that would make more elements than a script may hold, is refused whole, as the
//! other formats are, never imported in part.

mod docx;
pub use docx::from_docx;

use storyteller_core::{CoreError, Element, ElementKind, MAX_ELEMENTS, MAX_INPUT_BYTES, Script, fountain, inline};

/// A paragraph as the source gave it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Para {
    /// Text with Fountain inline markup for bold, italic and underline.
    text: String,
    /// The first line's indent from the left margin in twips, when the file says.
    indent: Option<i32>,
    centred: bool,
    right: bool,
    /// A Markdown heading's level.
    heading: Option<u8>,
    /// A later line of the same source paragraph (a line break, not a new paragraph): action
    /// or dialogue continues in the same element, as in Fountain.
    joined: bool,
    /// The type its style names.
    kind: Option<ElementKind>,
}

/// One block of paragraphs with no empty paragraph between them.
type Block = Vec<Para>;

/// Where each band of a screenplay layout starts, in twips from the left margin. Word
/// processors' screenplay layouts indent dialogue about 1", parentheticals about 1.5" and cues
/// about 2" or more; the bands start below those (0.5", 1.25", 1.75" and 3" for a transition)
/// so that a template a little off still lands in the right one.
const DIALOGUE_FROM: i32 = 720;
const PARENTHETICAL_FROM: i32 = 1800;
const CUE_FROM: i32 = 2520;
const TRANSITION_FROM: i32 = 4320;

/// Read an RTF file as a script.
pub fn from_rtf(bytes: &[u8]) -> Result<Script, CoreError> {
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(CoreError::TooLarge);
    }
    let document = craft_rtf::read(bytes).map_err(|_| CoreError::NotRtf)?;
    let mut blocks: Vec<Block> = vec![Vec::new()];
    for para in document.paras() {
        // A line break inside a paragraph (Shift-Enter) separates lines of the same block.
        let mut lines: Vec<Vec<inline::Run>> = vec![Vec::new()];
        for run in &para.runs {
            let style = inline::Style { bold: run.fmt.bold, italic: run.fmt.italic, underline: run.fmt.underline };
            for (n, piece) in run.text.split([craft_rtf::LINE_BREAK, craft_rtf::PAGE_BREAK, craft_rtf::COLUMN_BREAK]).enumerate() {
                if n > 0 {
                    lines.push(Vec::new());
                }
                if let Some(line) = lines.last_mut() {
                    line.push(inline::Run { text: piece.replace('\t', " "), style, note: false, revised: None });
                }
            }
        }
        let indent = para.left_indent.saturating_add(para.first_line_indent.max(0));
        let shape = Para {
            indent: Some(indent),
            centred: para.align == Some(craft_rtf::Align::Center),
            right: para.align == Some(craft_rtf::Align::Right),
            ..Para::default()
        };
        add_lines(&mut blocks, lines, &shape);
    }
    script(blocks)
}

/// Adds a paragraph's lines to the blocks; a blank line starts a new block.
fn add_lines(blocks: &mut Vec<Block>, lines: Vec<Vec<inline::Run>>, shape: &Para) {
    let mut joined = false;
    for line in lines {
        let text = markup(line);
        if text.is_empty() {
            if blocks.last().is_some_and(|block| !block.is_empty()) {
                blocks.push(Vec::new());
            }
            joined = false;
        } else if let Some(block) = blocks.last_mut() {
            block.push(Para { text, joined, ..shape.clone() });
            joined = true;
        }
    }
}

/// A line's runs as Fountain markup, runs of one style joined. Where styles meet in a way the
/// markup cannot say, the words come without them rather than with stray marks.
fn markup(line: Vec<inline::Run>) -> String {
    let mut runs: Vec<inline::Run> = Vec::new();
    for mut run in line {
        run.text = run.text.replace('\t', " ");
        match runs.last_mut() {
            Some(last) if !last.note && !run.note && last.style == run.style => last.text.push_str(&run.text),
            _ if run.text.is_empty() => {}
            _ => runs.push(run),
        }
    }
    let said: String = runs.iter().filter(|r| !r.note).map(|r| r.text.as_str()).collect();
    let text = inline::write(&runs);
    let text = if inline::plain(&text) == said {
        text
    } else {
        runs.iter_mut().for_each(|run| run.style = inline::Style::default());
        inline::write(&runs)
    };
    // Spaces alone are a blank line, whatever style they are in.
    if said.trim().is_empty() && !runs.iter().any(|run| run.note) { String::new() } else { text.trim().to_string() }
}

/// Read Markdown text as a script. Blocks are split at blank lines here, not by the Markdown
/// reader, which joins a paragraph's lines into one: in a screenplay each line counts. A line
/// the Markdown reader reads as a plain paragraph or a heading gives its heading level and its
/// emphasis; any other line (a list item, a quote, code, a rule, a link definition, a line with
/// a picture or a link) is kept as typed, so nothing in the file is lost. Fountain's `> … <`
/// (centred) and `>` (a transition) are honoured.
pub fn from_markdown(text: &str) -> Result<Script, CoreError> {
    if text.len() > MAX_INPUT_BYTES {
        return Err(CoreError::TooLarge);
    }
    let mut blocks: Vec<Block> = vec![Vec::new()];
    for line in text.lines() {
        if line.trim().is_empty() {
            blocks.push(Vec::new());
            continue;
        }
        let para = markdown_line(line).unwrap_or_else(|| as_typed(line));
        if let Some(block) = blocks.last_mut() {
            let joined = !block.is_empty();
            block.push(Para { joined, ..para });
        }
    }
    script(blocks)
}

/// A line read as Markdown, when it is a plain paragraph or a heading of text alone and reading
/// it keeps all its words.
fn markdown_line(line: &str) -> Option<Para> {
    let flow = craft_markdown::parse(line);
    let [craft_flow::FBlock::Para(para)] = flow.blocks.as_slice() else { return None };
    if para.list.is_some() {
        return None;
    }
    let heading = match para.kind {
        craft_flow::Kind::Normal => None,
        craft_flow::Kind::Heading(level) => Some(level.clamp(1, 6)),
        craft_flow::Kind::Title => Some(1),
        _ => return None,
    };
    let mut runs = Vec::new();
    for item in &para.inlines {
        match item {
            craft_flow::Inline::Text(text, fmt) if fmt.link.is_none() && !fmt.code => runs.push(inline::Run {
                text: text.replace('\n', " "),
                style: inline::Style { bold: fmt.bold, italic: fmt.italic, underline: fmt.underline },
                note: false,
                revised: None,
            }),
            craft_flow::Inline::Anchor(_) | craft_flow::Inline::AnchorEnd(_) => {}
            _ => return None,
        }
    }
    let text = inline::write(&runs).trim().to_string();
    (!inline::plain(&text).trim().is_empty()).then_some(Para { text, heading, ..Para::default() })
}

/// A line kept as typed: its characters escaped so none reads as markup.
fn as_typed(line: &str) -> Para {
    let line = line.trim();
    let (line, centred, right) = match line.strip_prefix('>').map(str::trim_start) {
        Some(rest) if rest.ends_with('<') => (rest.trim_end_matches('<').trim_end(), true, false),
        Some(rest) if !rest.is_empty() => (rest, false, true),
        _ => (line, false, false),
    };
    let run = inline::Run { text: line.to_string(), style: inline::Style::default(), note: false, revised: None };
    Para { text: inline::write(&[run]), centred, right, ..Para::default() }
}

/// The script the blocks make, or `TooManyElements` when it would be over the limit.
fn script(blocks: Vec<Block>) -> Result<Script, CoreError> {
    let blocks: Vec<Block> = blocks.into_iter().filter(|b| !b.is_empty()).collect();
    let indented = laid_out(blocks.iter().flatten());
    let mut elements = Vec::new();
    for block in &blocks {
        let mut speaking = false;
        for (n, para) in block.iter().enumerate() {
            let more = n + 1 < block.len();
            let kind = match para.kind {
                Some(kind) => kind,
                None if indented => by_layout(para, speaking),
                None => by_shape(para, speaking, more),
            };
            speaking = matches!(kind, ElementKind::Character | ElementKind::Parenthetical | ElementKind::Dialogue);
            if let Some(last) = elements
                .last_mut()
                .filter(|last: &&mut Element| para.joined && last.kind == kind && matches!(kind, ElementKind::Action | ElementKind::Dialogue))
            {
                last.text.push('\n');
                last.text.push_str(&para.text);
                continue;
            }
            let mut element = Element::new(kind, para.text.clone());
            if kind == ElementKind::Section {
                element.level = para.heading.unwrap_or(1);
            }
            if elements.len() >= MAX_ELEMENTS {
                return Err(CoreError::TooManyElements);
            }
            elements.push(element);
        }
    }
    Ok(Script { elements, ..Script::default() })
}

/// Whether the paragraphs are laid out as a screenplay, so their indents say their types: some
/// paragraph sits in the cue band, or paragraphs sit in two different bands. A document typed as
/// prose with a first-line indent has one band only and is read by shape.
fn laid_out<'a>(paras: impl Iterator<Item = &'a Para>) -> bool {
    let (mut dialogue, mut parenthetical) = (false, false);
    for indent in paras.filter_map(|p| p.indent) {
        if (CUE_FROM..TRANSITION_FROM).contains(&indent) {
            return true;
        }
        dialogue |= (DIALOGUE_FROM..PARENTHETICAL_FROM).contains(&indent);
        parenthetical |= (PARENTHETICAL_FROM..CUE_FROM).contains(&indent);
    }
    dialogue && parenthetical
}

/// A paragraph's type from its indent and alignment, its text settling the rest.
fn by_layout(para: &Para, speaking: bool) -> ElementKind {
    let plain = inline::plain(&para.text);
    let plain = plain.trim();
    let indent = para.indent.unwrap_or(0);
    if fountain::is_scene_heading(plain) {
        ElementKind::SceneHeading
    } else if para.heading.is_some() {
        ElementKind::Section
    } else if para.right || indent >= TRANSITION_FROM || fountain::is_transition(plain) {
        ElementKind::Transition
    } else if para.centred {
        ElementKind::Centered
    } else if indent >= CUE_FROM {
        ElementKind::Character
    } else if indent >= PARENTHETICAL_FROM || (speaking && is_parenthetical(plain)) {
        ElementKind::Parenthetical
    } else if indent >= DIALOGUE_FROM {
        ElementKind::Dialogue
    } else {
        ElementKind::Action
    }
}

/// A paragraph's type from its text and its place in the block, as Fountain reads plain text.
fn by_shape(para: &Para, speaking: bool, more: bool) -> ElementKind {
    let plain = inline::plain(&para.text);
    let plain = plain.trim();
    if fountain::is_scene_heading(plain) {
        ElementKind::SceneHeading
    } else if para.heading.is_some() {
        ElementKind::Section
    } else if fountain::is_transition(plain) || para.right {
        ElementKind::Transition
    } else if para.centred {
        ElementKind::Centered
    } else if speaking && is_parenthetical(plain) {
        ElementKind::Parenthetical
    } else if speaking {
        ElementKind::Dialogue
    } else if more && fountain::is_character_line(plain) {
        ElementKind::Character
    } else {
        ElementKind::Action
    }
}

fn is_parenthetical(text: &str) -> bool {
    text.starts_with('(') && text.ends_with(')')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(script: &Script) -> Vec<(ElementKind, &str)> {
        script.elements.iter().map(|e| (e.kind, e.text.as_str())).collect()
    }

    #[test]
    fn markdown_reads_as_a_screenplay() {
        let md = "INT. FIELD STATION - NIGHT\n\nRain on the roof.\n\nMARA\n(quietly)\nIs it *still* running?\n\nCUT TO:\n";
        let script = from_markdown(md).unwrap();
        assert_eq!(
            kinds(&script),
            [
                (ElementKind::SceneHeading, "INT. FIELD STATION - NIGHT"),
                (ElementKind::Action, "Rain on the roof."),
                (ElementKind::Character, "MARA"),
                (ElementKind::Parenthetical, "(quietly)"),
                (ElementKind::Dialogue, "Is it *still* running?"),
                (ElementKind::Transition, "CUT TO:"),
            ]
        );
    }

    #[test]
    fn a_markdown_heading_is_a_section_and_a_lone_capital_line_is_action() {
        let script = from_markdown("# Act One\n\nTHE GENERATOR COUGHS.\n").unwrap();
        assert_eq!(kinds(&script), [(ElementKind::Section, "Act One"), (ElementKind::Action, "THE GENERATOR COUGHS.")]);
        assert_eq!(script.elements[0].level, 1);
    }

    #[test]
    fn lines_of_one_paragraph_stay_one_action_or_speech() {
        let script = from_markdown("Rain on the roof.\nThe lamp swings.\n\nMARA\nIs it running?\nAnswer me.\n").unwrap();
        assert_eq!(
            kinds(&script),
            [
                (ElementKind::Action, "Rain on the roof.\nThe lamp swings."),
                (ElementKind::Character, "MARA"),
                (ElementKind::Dialogue, "Is it running?\nAnswer me."),
            ]
        );
    }

    #[test]
    fn rtf_typed_flush_left_reads_by_shape() {
        let rtf = br"{\rtf1\ansi\deff0 {\fonttbl{\f0 Courier;}}
\pard INT. FIELD STATION - NIGHT\par
\pard\par
\pard Rain on the {\b roof}.\par
\pard\par
\pard MARA\par
\pard Is it running?\par
}";
        let script = from_rtf(rtf).unwrap();
        assert_eq!(
            kinds(&script),
            [
                (ElementKind::SceneHeading, "INT. FIELD STATION - NIGHT"),
                (ElementKind::Action, "Rain on the **roof**."),
                (ElementKind::Character, "MARA"),
                (ElementKind::Dialogue, "Is it running?"),
            ]
        );
    }

    #[test]
    fn rtf_laid_out_as_a_screenplay_reads_by_indent() {
        // Cue at 2.2", parenthetical at 1.6", dialogue at 1", a transition set right; no empty
        // paragraphs between them, as a word processor's spacing would leave.
        let rtf = br"{\rtf1\ansi\deff0 {\fonttbl{\f0 Courier;}}
\pard EXT. RIDGE - DAY\par
\pard Wind.\par
\pard\li3168 MARA\par
\pard\li2304 (shouting)\par
\pard\li1440 Hold the line!\par
\pard Elan pulls.\par
\pard\qr DISSOLVE TO:\par
}";
        let script = from_rtf(rtf).unwrap();
        assert_eq!(
            kinds(&script),
            [
                (ElementKind::SceneHeading, "EXT. RIDGE - DAY"),
                (ElementKind::Action, "Wind."),
                (ElementKind::Character, "MARA"),
                (ElementKind::Parenthetical, "(shouting)"),
                (ElementKind::Dialogue, "Hold the line!"),
                (ElementKind::Action, "Elan pulls."),
                (ElementKind::Transition, "DISSOLVE TO:"),
            ]
        );
    }

    #[test]
    fn a_line_that_is_only_a_note_is_kept() {
        let script = from_rtf(br"{\rtf1 One.\par [[check this]]\par Two.\par}").unwrap();
        let all: String = script.elements.iter().map(|e| e.text.clone()).collect::<Vec<_>>().join(" ");
        assert!(all.contains("[[check this]]"), "{all}");
    }

    #[test]
    fn text_that_is_not_rtf_is_refused() {
        assert!(matches!(from_rtf(b"INT. HOUSE - DAY"), Err(CoreError::NotRtf)));
    }

    #[test]
    fn empty_files_make_empty_scripts() {
        assert!(from_markdown("").unwrap().elements.is_empty());
        assert!(from_rtf(b"{\\rtf1").unwrap().elements.is_empty());
    }

    #[test]
    fn oversize_files_are_refused_not_cut_short() {
        let mut rtf = b"{\\rtf1 ".to_vec();
        rtf.resize(MAX_INPUT_BYTES + 1, b'a');
        assert!(matches!(from_rtf(&rtf), Err(CoreError::TooLarge)));
        assert!(matches!(from_markdown(&"a".repeat(MAX_INPUT_BYTES + 1)), Err(CoreError::TooLarge)));
    }

    #[test]
    fn a_script_over_the_element_limit_is_refused_whole() {
        let at_limit = "word\n\n".repeat(MAX_ELEMENTS);
        assert_eq!(from_markdown(&at_limit).unwrap().elements.len(), MAX_ELEMENTS);
        let over = "word\n\n".repeat(MAX_ELEMENTS + 1);
        assert!(matches!(from_markdown(&over), Err(CoreError::TooManyElements)));
    }

    #[test]
    fn markdown_lines_that_are_not_plain_paragraphs_are_kept_as_typed() {
        let md = "- Rain.\n\n1. The lamp.\n\n    indented line\n\n---\n\n[ref]: https://example.com\n\nSee [the map](https://example.com) and `code`.\n\n<!-- a comment -->\n";
        let script = from_markdown(md).unwrap();
        let plain: Vec<String> = script.elements.iter().map(|e| inline::plain(&e.text)).collect();
        assert_eq!(
            plain,
            [
                "- Rain.",
                "1. The lamp.",
                "indented line",
                "---",
                "[ref]: https://example.com",
                "See [the map](https://example.com) and `code`.",
                "<!-- a comment -->"
            ]
        );
        assert!(script.elements.iter().all(|e| e.kind == ElementKind::Action));
    }

    #[test]
    fn fountain_centred_and_transition_marks_are_honoured() {
        let script = from_markdown("> THE END <\n\n> SMASH CUT TO:\n").unwrap();
        assert_eq!(kinds(&script), [(ElementKind::Centered, "THE END"), (ElementKind::Transition, "SMASH CUT TO:")]);
    }

    #[test]
    fn dialogue_starting_with_a_dash_keeps_it() {
        let script = from_markdown("MARA\n- and then nothing.\n").unwrap();
        assert_eq!(kinds(&script), [(ElementKind::Character, "MARA"), (ElementKind::Dialogue, "- and then nothing.")]);
    }

    #[test]
    fn prose_with_a_first_line_indent_is_read_by_shape() {
        // Every paragraph indented 0.5" on its first line: one band, so not a screenplay layout.
        let rtf = br"{\rtf1\ansi\deff0 {\fonttbl{\f0 Courier;}}
\pard\fi720 INT. HUT - DAY\par
\pard\par
\pard\fi720 NORA\par
\pard\fi720 It held.\par
\pard\par
\pard\fi720 The wind drops.\par
}";
        let script = from_rtf(rtf).unwrap();
        assert_eq!(
            kinds(&script),
            [
                (ElementKind::SceneHeading, "INT. HUT - DAY"),
                (ElementKind::Character, "NORA"),
                (ElementKind::Dialogue, "It held."),
                (ElementKind::Action, "The wind drops."),
            ]
        );
    }

    #[test]
    fn every_word_survives_any_guess() {
        // Whatever types the paragraphs get, the words all come through.
        let rtf = br"{\rtf1\ansi\deff0 {\fonttbl{\f0 Courier;}}
\pard\li3168 alpha\par
\pard\li1440 BRAVO\line charlie\par
\pard\qc delta\par
\pard\li5000 echo\par
\trowd\cellx2000 foxtrot\cell\row
}";
        let script = from_rtf(rtf).unwrap();
        let all: String = script.elements.iter().map(|e| inline::plain(&e.text)).collect::<Vec<_>>().join(" ");
        for word in ["alpha", "BRAVO", "charlie", "delta", "echo", "foxtrot"] {
            assert!(all.contains(word), "{word} in {all:?}");
        }
    }
}
