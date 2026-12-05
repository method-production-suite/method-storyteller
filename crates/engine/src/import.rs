//! Scripts typed in a word processor or a text editor: RTF (`craft-rtf`) and Markdown
//! (`craft-markdown`), read into paragraphs and typed here as screenplay elements.
//!
//! A paragraph's type comes from its layout where the file has one: an RTF script set up in a
//! word processor indents dialogue, parentheticals and cues by the usual amounts and sets
//! transitions to the right. Without indents it comes from the paragraph's shape, the way
//! Fountain reads plain text: a line starting `INT.` or `EXT.` is a scene heading, an
//! upper-case name followed by more text in the same block is a cue, the text under it is
//! dialogue, a bracketed line in a speech a parenthetical, an upper-case line ending `TO:` a
//! transition. Bold, italic and underline are kept. Nothing writes back to these files.

use storyteller_core::{Element, ElementKind, MAX_ELEMENTS, Script, fountain, inline};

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
}

/// One block of paragraphs with no empty paragraph between them.
type Block = Vec<Para>;

/// The indents (twips from the left margin) a word processor's screenplay layout uses, as
/// bands: dialogue about 1", parentheticals about 1.5", cues about 2" and more.
const DIALOGUE_FROM: i32 = 720;
const PARENTHETICAL_FROM: i32 = 1800;
const CUE_FROM: i32 = 2520;
const TRANSITION_FROM: i32 = 4320;

/// Read an RTF file as a script. `None` when it is not RTF.
pub fn from_rtf(bytes: &[u8]) -> Option<Script> {
    let document = craft_rtf::read(bytes).ok()?;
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
        let mut joined = false;
        for line in lines {
            let text = inline::write(&line).trim().to_string();
            if inline::plain(&text).trim().is_empty() {
                blocks.push(Vec::new());
                joined = false;
            } else if let Some(block) = blocks.last_mut() {
                block.push(Para { text, joined, ..shape.clone() });
                joined = true;
            }
        }
    }
    Some(script(blocks))
}

/// Read Markdown text as a script. Blocks are split at blank lines here, not by the Markdown
/// reader, which joins a paragraph's lines into one: in a screenplay each line counts. Each line
/// is read as Markdown for its heading and its emphasis.
pub fn from_markdown(text: &str) -> Script {
    let mut blocks: Vec<Block> = vec![Vec::new()];
    for line in text.lines() {
        if line.trim().is_empty() {
            blocks.push(Vec::new());
            continue;
        }
        let flow = craft_markdown::parse(line);
        let Some(craft_flow::FBlock::Para(para)) = flow.blocks.first() else { continue };
        let heading = match para.kind {
            craft_flow::Kind::Heading(level) => Some(level.clamp(1, 6)),
            craft_flow::Kind::Title => Some(1),
            craft_flow::Kind::Rule => continue,
            _ => None,
        };
        let runs: Vec<inline::Run> = para
            .inlines
            .iter()
            .filter_map(|item| match item {
                craft_flow::Inline::Text(text, fmt) => Some(inline::Run {
                    text: text.replace('\n', " "),
                    style: inline::Style { bold: fmt.bold, italic: fmt.italic, underline: fmt.underline },
                    note: false,
                    revised: None,
                }),
                _ => None,
            })
            .collect();
        let text = inline::write(&runs).trim().to_string();
        if let Some(block) = blocks.last_mut()
            && !inline::plain(&text).trim().is_empty()
        {
            let joined = !block.is_empty();
            block.push(Para { text, heading, joined, ..Para::default() });
        }
    }
    script(blocks)
}

/// The script the blocks make.
fn script(blocks: Vec<Block>) -> Script {
    let blocks: Vec<Block> = blocks.into_iter().filter(|b| !b.is_empty()).collect();
    // Indents decide only when the file uses them: a script typed flush left has none.
    let indented = blocks.iter().flatten().any(|p| p.indent.is_some_and(|i| i >= DIALOGUE_FROM));
    let mut elements = Vec::new();
    for block in &blocks {
        let mut speaking = false;
        for (n, para) in block.iter().enumerate() {
            if elements.len() >= MAX_ELEMENTS {
                break;
            }
            let more = n + 1 < block.len();
            let kind = if indented { by_layout(para, speaking) } else { by_shape(para, speaking, more) };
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
            elements.push(element);
        }
    }
    Script { elements, ..Script::default() }
}

/// A paragraph's type from its indent and alignment, its text settling the rest.
fn by_layout(para: &Para, speaking: bool) -> ElementKind {
    let plain = inline::plain(&para.text);
    let plain = plain.trim();
    let indent = para.indent.unwrap_or(0);
    if fountain::is_scene_heading(plain) {
        ElementKind::SceneHeading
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
        let script = from_markdown(md);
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
        let script = from_markdown("# Act One\n\nTHE GENERATOR COUGHS.\n");
        assert_eq!(kinds(&script), [(ElementKind::Section, "Act One"), (ElementKind::Action, "THE GENERATOR COUGHS.")]);
        assert_eq!(script.elements[0].level, 1);
    }

    #[test]
    fn lines_of_one_paragraph_stay_one_action_or_speech() {
        let script = from_markdown("Rain on the roof.\nThe lamp swings.\n\nMARA\nIs it running?\nAnswer me.\n");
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
        let script = from_rtf(rtf).expect("RTF");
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
        let script = from_rtf(rtf).expect("RTF");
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
    fn text_that_is_not_rtf_is_refused() {
        assert!(from_rtf(b"INT. HOUSE - DAY").is_none());
    }

    #[test]
    fn hostile_markdown_stays_within_the_element_limit() {
        let many = "word\n\n".repeat(1000);
        assert_eq!(from_markdown(&many).elements.len(), 1000);
        assert!(from_markdown("").elements.is_empty());
        assert!(from_rtf(b"{\\rtf1").is_some_and(|s| s.elements.is_empty()));
    }
}
