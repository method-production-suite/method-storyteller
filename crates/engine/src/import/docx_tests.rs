#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use super::*;
use storyteller_core::inline;

const W: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\"";
const OFFICE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

fn member(name: &str, text: &str) -> ArchiveEntry {
    let data = text.as_bytes().to_vec();
    ArchiveEntry { name: name.into(), method: 0, crc32: crc32fast::hash(&data), size: data.len() as u32, data }
}

/// A Word document: its body, and any other parts of it by kind.
fn docx(body: &str, parts: &[(&str, &str)]) -> Vec<u8> {
    let mut rels = String::from("<Relationships>");
    let mut members = vec![member(
        "_rels/.rels",
        &format!("<Relationships><Relationship Id=\"a\" Type=\"{OFFICE}/officeDocument\" Target=\"word/document.xml\"/></Relationships>"),
    )];
    for (n, (kind, inside)) in parts.iter().enumerate() {
        rels.push_str(&format!("<Relationship Id=\"r{n}\" Type=\"{OFFICE}/{kind}\" Target=\"{kind}{n}.xml\"/>"));
        members.push(member(&format!("word/{kind}{n}.xml"), &format!("<w:part {W}>{inside}</w:part>")));
    }
    rels.push_str("</Relationships>");
    members.push(member("word/_rels/document.xml.rels", &rels));
    members.push(member("word/document.xml", &format!("<?xml version=\"1.0\"?><w:document {W}><w:body>{body}</w:body></w:document>")));
    members.push(member("[Content_Types].xml", "<Types/>"));
    container::write_document(b"<unused/>", &members).unwrap()
}

/// A paragraph with some properties.
fn p(props: &str, text: &str) -> String {
    format!("<w:p><w:pPr>{props}</w:pPr><w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r></w:p>")
}

fn read(body: &str, parts: &[(&str, &str)]) -> Vec<(ElementKind, String)> {
    from_docx(&docx(body, parts)).unwrap().elements.into_iter().map(|e| (e.kind, e.text)).collect()
}

fn texts(body: &str, parts: &[(&str, &str)]) -> Vec<String> {
    read(body, parts).into_iter().map(|(_, text)| text).collect()
}

fn reason(bytes: &[u8]) -> String {
    from_docx(bytes).expect_err("refused").to_string()
}

#[test]
fn a_script_typed_flush_left_reads_by_shape() {
    let body = [
        p("", "INT. HUT - DAY"),
        p("", ""),
        p("", "Rain."),
        p("", ""),
        p("", "NORA"),
        p("", "(low)"),
        p("", "It held."),
        p("", ""),
        p("", "CUT TO:"),
    ]
    .concat();
    use ElementKind::*;
    assert_eq!(
        read(&body, &[]),
        [
            (SceneHeading, "INT. HUT - DAY".into()),
            (Action, "Rain.".into()),
            (Character, "NORA".into()),
            (Parenthetical, "(low)".into()),
            (Dialogue, "It held.".to_string()),
            (Transition, "CUT TO:".into()),
        ]
    );
}

#[test]
fn indents_come_from_the_paragraph_its_style_tabs_and_units() {
    use ElementKind::*;
    let styles = "<w:style w:type=\"paragraph\" w:styleId=\"base\"><w:name w:val=\"Speech\"/><w:pPr><w:ind w:left=\"1440\"/></w:pPr></w:style>\
                  <w:style w:type=\"paragraph\" w:styleId=\"said\"><w:basedOn w:val=\"base\"/></w:style>";
    let body = [
        p("<w:ind w:start=\"2.2in\"/>", "Nora"),
        p("<w:ind w:left=\"2000\"/>", "low"),
        p("<w:pStyle w:val=\"said\"/>", "It held."),
        p("", "Wind."),
        p("", "\t\t\t\tNORA"),
        p("<w:jc w:val=\"end\"/>", "Fade out"),
    ]
    .concat();
    let kinds: Vec<ElementKind> = read(&body, &[("styles", styles)]).into_iter().map(|(kind, _)| kind).collect();
    assert_eq!(kinds, [Character, Parenthetical, Dialogue, Action, Character, Transition]);
}

#[test]
fn a_templates_style_names_give_the_types_and_its_capitals_show() {
    use ElementKind::*;
    let style = |id: &str, name: &str, caps: &str| {
        format!("<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:rPr>{caps}</w:rPr></w:style>")
    };
    let styles = [
        style("a", "Scene Heading", "<w:caps/>"),
        style("b", "CHARACTER", "<w:caps w:val=\"true\"/>"),
        style("c", "Dialogue", ""),
        style("d", "Action", ""),
    ]
    .concat();
    let body = [("a", "the hut, later"), ("d", "Rain."), ("b", "Nora"), ("c", "It held."), ("d", "She goes.")]
        .map(|(id, text)| p(&format!("<w:pStyle w:val=\"{id}\"/>"), text))
        .concat();
    assert_eq!(
        read(&body, &[("styles", &styles)]),
        [
            (SceneHeading, "THE HUT, LATER".into()),
            (Action, "Rain.".into()),
            (Character, "NORA".into()),
            (Dialogue, "It held.".into()),
            (Action, "She goes.".to_string()),
        ]
    );
}

#[test]
fn bold_italic_and_underline_are_kept_however_the_runs_are_cut() {
    let run = |props: &str, text: &str| format!("<w:r><w:rPr>{props}</w:rPr><w:t xml:space=\"preserve\">{text}</w:t></w:r>");
    let line = |runs: &[String]| {
        texts(
            &format!("<w:p>{}</w:p>", runs.concat()),
            &[("styles", "<w:style w:type=\"character\" w:styleId=\"em\"><w:rPr><w:i/></w:rPr></w:style>")],
        )
        .remove(0)
    };
    assert_eq!(line(&[run("", "a "), run("<w:b/>", "bo"), run("<w:b w:val=\"1\"/>", "ld"), run("", " word")]), "a **bold** word");
    assert_eq!(
        line(&[
            run("<w:rStyle w:val=\"em\"/>", "em"),
            run("", " "),
            run("<w:u w:val=\"single\"/>", "un"),
            run("<w:b w:val=\"0\"/><w:u w:val=\"none\"/>", " off")
        ]),
        "*em* _un_ off"
    );
    // A record of earlier formatting is not the formatting.
    assert_eq!(line(&[run("<w:rPrChange><w:rPr><w:b/></w:rPr></w:rPrChange>", "plain")]), "plain");
    // Marks typed by hand stay as typed, and styles that meet with no space lose no letters.
    assert_eq!(inline::plain(&line(&[run("", "2 * 3 _x_")])), "2 * 3 _x_");
    assert_eq!(inline::plain(&line(&[run("<w:b/>", "bold"), run("<w:i/>", "italic")])), "bolditalic");
}

#[test]
fn the_document_reads_as_it_reads_in_word() {
    let body = "<w:p><w:r><w:t>One</w:t></w:r><w:ins><w:r><w:t xml:space=\"preserve\"> added</w:t></w:r></w:ins><w:del><w:r><w:delText>gone</w:delText></w:r></w:del>\
        <w:moveFrom><w:r><w:t>moved</w:t></w:r></w:moveFrom><w:moveTo><w:r><w:t xml:space=\"preserve\"> moved</w:t></w:r></w:moveTo></w:p>\
        <w:p><w:hyperlink><w:r><w:t>link</w:t></w:r></w:hyperlink><w:r><w:fldChar/><w:instrText>PAGE code</w:instrText></w:r><w:fldSimple><w:r><w:t xml:space=\"preserve\"> field</w:t></w:r></w:fldSimple>\
        <w:r><w:noBreakHyphen/><w:t>hy&amp;&#233;</w:t><w:tab/><w:sym w:char=\"2713\"/></w:r></w:p>\
        <w:sdt><w:sdtContent><w:p><w:r><w:t>control</w:t></w:r></w:p></w:sdtContent></w:sdt>\
        <w:tbl><w:tr><w:tc><w:p><w:r><w:t>cell a</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>cell b</w:t></w:r></w:p></w:tc></w:tr></w:tbl>\
        <w:p><w:r><w:t>up</w:t><w:br/><w:t>down</w:t></w:r></w:p>";
    assert_eq!(texts(body, &[]), ["One added moved", "link field-hy&é ✓", "control", "cell a", "cell b", "up\ndown"]);
}

#[test]
fn a_text_box_comes_in_once() {
    let a_box = |text: &str| format!("<w:txbxContent><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:txbxContent>");
    let both = |first: &str, second: &str| {
        format!(
            "<w:p><w:r><mc:AlternateContent><mc:Choice>{first}</mc:Choice><mc:Fallback><w:pict>{second}</w:pict></mc:Fallback></mc:AlternateContent><w:t>around</w:t></w:r></w:p>"
        )
    };
    assert_eq!(texts(&both(&a_box("boxed"), &a_box("boxed")), &[]), ["boxed", "around"]);
    assert_eq!(texts(&both("<w:drawing/>", &a_box("only here")), &[]), ["only here", "around"], "the second way, when only it has the words");
}

#[test]
fn only_the_first_choice_with_words_comes_in() {
    let choice = |text: &str| format!("<mc:Choice><w:t>{text}</w:t></mc:Choice>");
    let body = format!(
        "<w:p><w:r><mc:AlternateContent>{}{}{}<mc:Fallback><w:t>four</w:t></mc:Fallback></mc:AlternateContent></w:r></w:p>",
        choice(""),
        choice("two"),
        choice("three")
    );
    assert_eq!(texts(&body, &[]), ["two"]);
}

#[test]
fn hidden_text_is_a_note() {
    let run = |props: &str, text: &str| format!("<w:r><w:rPr>{props}</w:rPr><w:t xml:space=\"preserve\">{text}</w:t></w:r>");
    let body = format!(
        "<w:p>{}</w:p>",
        [
            run("", "Rain. "),
            run("<w:vanish/>", "not "),
            run("<w:vanish/><w:b/>", "yet"),
            run("<w:vanish w:val=\"0\"/>", " Wind."),
            run("<w:vanish/>", " ")
        ]
        .concat()
    );
    assert_eq!(texts(&body, &[]), ["Rain. [[not yet]] Wind."]);
}

#[test]
fn words_outside_the_text_come_in_as_notes() {
    let notes = "<w:footnote w:id=\"-1\"><w:p><w:r><w:separator/></w:r></w:p></w:footnote><w:footnote w:id=\"2\"><w:p><w:r><w:t>See</w:t></w:r></w:p><w:p><w:r><w:t>map [a]]</w:t></w:r></w:p></w:footnote>";
    let comments = "<w:comment w:id=\"2\" w:author=\"A. Writer\"><w:p><w:r><w:t>Louder?</w:t></w:r></w:p></w:comment><w:comment w:id=\"3\"><w:p><w:r><w:t>Adrift.</w:t></w:r></w:p></w:comment>";
    let parts = [
        ("footnotes", notes),
        ("comments", comments),
        ("header", "<w:p><w:r><w:t>THE HUT</w:t></w:r></w:p>"),
        ("header", "<w:p><w:r><w:t>THE HUT</w:t></w:r></w:p>"),
        ("footer", "<w:p><w:r><w:t>12.</w:t></w:r></w:p>"),
    ];
    let body = "<w:p><w:r><w:t>INT. HUT - DAY</w:t><w:commentReference w:id=\"2\"/></w:r></w:p><w:p><w:r><w:t>Rain</w:t></w:r><w:r><w:footnoteReference w:id=\"2\"/></w:r><w:r><w:footnoteReference w:id=\"2\"/></w:r><w:r><w:t>.</w:t></w:r></w:p>";
    let read = read(body, &parts);
    assert_eq!(
        read.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>(),
        ["[[Header: THE HUT]]", "INT. HUT - DAY[[Louder?]]", "Rain[[See map (a))]].", "[[Adrift.]]"]
    );
    assert_eq!(read[1].0, ElementKind::SceneHeading);
    let script = from_docx(&docx(body, &parts)).unwrap();
    let page = storyteller_core::paginate::render_text(&storyteller_core::paginate::paginate(&script, &Default::default()));
    assert!(
        page.contains("INT. HUT - DAY") && page.contains("Rain.") && !page.contains("HUT]]") && !page.contains("Louder"),
        "notes do not print: {page}"
    );
}

#[test]
fn what_cannot_come_in_whole_is_refused_with_a_reason() {
    assert!(reason(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1]).contains("password"));
    assert!(reason(b"INT. HUT - DAY").contains("not a .docx document"));
    assert!(reason(&container::write_document(b"<document/>", &[]).unwrap()).contains("no script"));
    assert!(reason(&docx("<w:altChunk/>", &[])).contains("another document"));
    assert!(matches!(from_docx(&vec![0; MAX_INPUT_BYTES + 1]), Err(FileError::Format(CoreError::TooLarge))));
    // Text that stops part way, an entity bomb, and a part that is not there.
    assert!(from_docx(&docx("<w:p><w:r><w:t>cut", &[])).is_err());
    assert!(from_docx(&docx("<w:p><w:r><w:t>&bomb;</w:t></w:r></w:p>", &[])).is_err());
    let good = docx(&p("", "Rain."), &[("styles", "")]);
    let archive = container::read_members(&good).unwrap();
    let without: Vec<ArchiveEntry> =
        archive.into_iter().filter(|e| e.name != "word/styles0.xml").chain([member("[Content_Types].xml", "<Types/>")]).collect();
    assert!(reason(&container::write_document(b"", &without).unwrap()).contains("damaged"));
    // One changed letter, which the archive's checksum catches.
    let mut changed = good.clone();
    let at = changed.windows(5).position(|w| w == b"Rain.").unwrap();
    changed[at] = b'P';
    assert!(reason(&changed).contains("damaged"));
    assert!(from_docx(&good).is_ok());
    let many = "<w:p><w:r><w:t>a</w:t></w:r></w:p>".repeat(MAX_ELEMENTS + 1);
    assert!(matches!(from_docx(&docx(&many, &[])), Err(FileError::Format(CoreError::TooManyElements))));
    let deep = format!("{}{}", "<w:x>".repeat(5000), "</w:x>".repeat(5000));
    assert!(from_docx(&docx(&deep, &[])).is_err());
}

#[test]
fn hostile_documents_stay_bounded() {
    let started = std::time::Instant::now();
    // Blank paragraphs, scraps of text, and styles based on each other, by the hundred thousand.
    assert!(read(&"<w:p/>".repeat(500_000), &[]).is_empty());
    let scraps = format!("<w:p><w:r>{}</w:r></w:p>", "<w:t>a</w:t>".repeat(300_000));
    assert_eq!(texts(&scraps, &[])[0].len(), 300_000);
    let ring = "<w:style w:type=\"paragraph\" w:styleId=\"a\"><w:basedOn w:val=\"b\"/></w:style><w:style w:type=\"paragraph\" w:styleId=\"b\"><w:basedOn w:val=\"a\"/></w:style>";
    assert_eq!(texts(&p("<w:pStyle w:val=\"a\"/>", "Rain."), &[("styles", ring)]), ["Rain."]);
    // One comment pointed to over and over comes in once.
    let comment = format!("<w:comment w:id=\"1\"><w:p><w:r><w:t>{}</w:t></w:r></w:p></w:comment>", "x".repeat(100_000));
    let pointing = format!("<w:p><w:r><w:t>a</w:t>{}</w:r></w:p>", "<w:commentReference w:id=\"1\"/>".repeat(50_000));
    assert!(texts(&pointing, &[("comments", &comment)])[0].len() < 100_100);
    // A long id, which every paragraph or line that names it would look up again.
    let long = "i".repeat(1_000_000);
    for body in [
        format!("<w:p><w:pPr><w:pStyle w:val=\"{long}\"/></w:pPr><w:r><w:t>a</w:t></w:r></w:p>"),
        format!("<w:p><w:r><w:rPr><w:rStyle w:val=\"{long}\"/></w:rPr>{}</w:r></w:p>", "<w:t>a</w:t><w:br/>".repeat(5000)),
    ] {
        assert!(reason(&docx(&body, &[])).contains("too long"));
    }
    let comments = format!("<w:comment w:id=\"{long}\">{}</w:comment>", "<w:p><w:r><w:t>a</w:t></w:r></w:p>".repeat(5000));
    assert!(reason(&docx(&p("", "a"), &[("comments", &comments)])).contains("too long"));
    let based = format!("<w:style w:styleId=\"{long}\"/>");
    assert!(reason(&docx(&p("", "a"), &[("styles", &based)])).contains("too long"));
    // A long style name every other style is based on.
    let named = format!("<w:style w:styleId=\"a\"><w:name w:val=\"{long}\"/></w:style>");
    let styles: String = (0..20_000).map(|n| format!("<w:style w:styleId=\"s{n}\"><w:basedOn w:val=\"a\"/></w:style>")).collect();
    assert_eq!(texts(&p("", "a"), &[("styles", &(named + &styles))]), ["a"]);
    // One header named ten thousand times is read once.
    let words = p("", &"word ".repeat(20_000));
    let mut members = container::read_members(&docx(&p("", "a"), &[("header", &words)])).unwrap();
    let relation = format!("<Relationship Type=\"{OFFICE}/header\" Target=\"header0.xml\"/>");
    members.retain(|m| m.name != "word/_rels/document.xml.rels");
    members.push(member("word/_rels/document.xml.rels", &format!("<Relationships>{}</Relationships>", relation.repeat(10_000))));
    members.push(member("[Content_Types].xml", "<Types/>"));
    assert_eq!(from_docx(&container::write_document(b"", &members).unwrap()).unwrap().elements.len(), 2);
    // Lines past counting.
    let lines = format!("<w:p><w:r>{}</w:r></w:p>", "<w:t>a</w:t><w:br/>".repeat(MAX_PIECES / 2 + 1));
    assert!(matches!(from_docx(&docx(&lines, &[])), Err(FileError::Format(CoreError::TooManyElements))));
    assert!(started.elapsed() < std::time::Duration::from_secs(30), "{:?}", started.elapsed());
}

/// Every word of a document comes through, whatever is done to its XML, or the file is refused:
/// damage that leaves the archive itself sound, so it reaches the reader.
#[test]
fn damaged_xml_is_read_or_refused_and_never_panics() {
    let body = [
        p("<w:ind w:left=\"3168\"/>", "NORA"),
        p("<w:ind w:left=\"1440\"/>", "It held."),
        "<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>a</w:t><w:br/><w:footnoteReference w:id=\"1\"/></w:r></w:p>".into(),
    ]
    .concat();
    let styles = "<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"n\"><w:name w:val=\"Normal\"/><w:pPr><w:ind w:firstLine=\"720\"/></w:pPr></w:style>";
    let notes = "<w:footnote w:id=\"1\"><w:p><w:r><w:t>See map.</w:t></w:r></w:p></w:footnote>";
    let mut seed = 0x5eed_d0c5_u64;
    let mut next = move |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n.max(1) as u64) as usize
    };
    let mut hurt = |text: &str| {
        let mut bytes = text.as_bytes().to_vec();
        for _ in 0..=next(3) {
            let at = next(bytes.len());
            match next(3) {
                0 => bytes[at] = b"<>/&;\"= aw1"[next(11)],
                1 => drop(bytes.remove(at)),
                _ => {
                    let piece = bytes[at..(at + next(40)).min(bytes.len())].to_vec();
                    bytes.splice(at..at, piece);
                }
            }
        }
        String::from_utf8_lossy(&bytes).into_owned()
    };
    for _ in 0..3000 {
        let _ = from_docx(&docx(&hurt(&body), &[("styles", &hurt(styles)), ("footnotes", &hurt(notes))]));
    }
}
