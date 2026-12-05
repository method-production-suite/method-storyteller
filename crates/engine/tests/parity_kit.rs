#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

//! The files for the parity session with the licensed reference app (M7): invented scripts,
//! written by Method Storyteller, in `tests/fixtures/parity/`. The click list that uses them is
//! `docs/research/parity-session.md`. This test fails when a file is out of date; rerun it with
//! `STORYTELLER_WRITE_CHECK_FILES=1` to write them again.

use storyteller_core::layout::Layout;
use storyteller_core::model::TvShape;
use storyteller_core::paginate::paginate;
use storyteller_core::{Element, ElementKind as K, Script, fdx, fountain};

/// A feature script with every element type, styles, notes, dual dialogue, scene numbers, a
/// synopsis and a title page (question 1).
const FULL: &str = "Title: THE FIELD STATION
Credit: written by
Author: A. Writer
Draft date: Parity draft

# ACT ONE

= Mara finds the generator failing.

INT. FIELD STATION - NIGHT #1#

Rain hammers the roof. A **generator** coughs, *once*, then _twice_. [[Is the generator on screen?]]

MARA
(to herself)
Not tonight.

BEN
Hold the lamp.

MARA ^
I am holding it.

~Down by the water, the lamps go out

> THE STATION <

CUT TO:

EXT. RIDGE - DAY #2#

Wind across the grass.

THE MAST

Its lights blink red.
";

/// A plain script of about four pages: locking, revisions, line spacing and the summary
/// (questions 3, 4, 7 and 9).
fn plain() -> String {
    let mut out = String::new();
    for n in 1..=8 {
        out.push_str(&format!(
            "INT. FIELD STATION - ROOM {n} - NIGHT #{n}#\n\n\
             Rain on the roof of room {n}. The lamp swings on its wire and the shadows swing with it.\n\n\
             MARA\nWe check room {n}, then the next one. Nobody sleeps until the mast is back up.\n\n\
             BEN\n(tired)\nThe mast can wait an hour.\n\n\
             MARA\nThe mast has waited all week.\n\n\
             She pulls on her coat and goes out into the rain.\n\n"
        ));
    }
    out
}

fn script_of(source: &str) -> Script {
    fountain::parse(source).unwrap()
}

/// `case` placed at the bottom of page 1: after the most filler action that still leaves it
/// starting on page 1, moved by `shift` paragraphs (back to let the break fall inside it, or one
/// on to make it just too long for the page).
fn at_the_break(case: &str, shift: isize) -> Script {
    let layout = Layout::default();
    let build = |n: usize| {
        let mut source = String::from("INT. FIELD STATION - NIGHT\n\n");
        for i in 0..n {
            source.push_str(&format!("The rain keeps on, line {}.\n\n", i + 1));
        }
        source.push_str(case);
        script_of(&source)
    };
    let starts_on_page_one = |n: usize| {
        let script = build(n);
        let first = 1 + n; // the heading, then n filler paragraphs
        paginate(&script, &layout).element_pages.get(first) == Some(&1)
    };
    let most = (0..80).take_while(|n| starts_on_page_one(*n)).last().unwrap();
    build(most.saturating_add_signed(shift))
}

/// The one-hour TV layout with a short scene in every act (question 1).
fn tv() -> Script {
    let skeleton = Script::tv(TvShape::default());
    let mut elements = Vec::new();
    let mut act = 0;
    for element in &skeleton.elements {
        match element.kind {
            K::NewAct => {
                act += 1;
                elements.push(element.clone());
                elements.push(Element::new(K::SceneHeading, format!("INT. FIELD STATION - NIGHT ({act})")));
                elements.push(Element::new(K::Action, "The lamp swings."));
                elements.push(Element::new(K::Character, "MARA"));
                elements.push(Element::new(K::Dialogue, format!("Act {act}, and still raining.")));
            }
            K::EndOfAct => elements.push(element.clone()),
            _ => {}
        }
    }
    Script { elements, ..skeleton }
}

/// The smallest file the format allows: paragraphs and nothing else (question 1).
const MINIMAL: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="no" ?>
<FinalDraft DocumentType="Script" Template="No" Version="5">
  <Content>
    <Paragraph Type="Scene Heading"><Text>INT. FIELD STATION - NIGHT</Text></Paragraph>
    <Paragraph Type="Action"><Text>The lamp swings.</Text></Paragraph>
    <Paragraph Type="Character"><Text>MARA</Text></Paragraph>
    <Paragraph Type="Dialogue"><Text>Not tonight.</Text></Paragraph>
  </Content>
</FinalDraft>
"#;

/// Every file of the kit, by name.
fn kit() -> Vec<(&'static str, String)> {
    let mut full = script_of(FULL);
    // Fountain has no shot; THE MAST is one.
    if let Some(shot) = full.elements.iter_mut().find(|e| e.text == "THE MAST") {
        shot.kind = K::Shot;
    }
    let speech = "MARA\nWe check every room tonight, then the store, then the mast, then the shed by the water, and nobody sleeps until the lights are back. I mean it. Every room, every lamp, every wire, and then the mast again, because the mast is the one that matters and the mast is the one that keeps failing when nobody is looking at it.\n\n";
    let dual = "MARA\nWe check every room tonight, then the store, then the mast, then the shed by the water.\n\nBEN ^\nWe check nothing until morning. The rain will stop, the wind will drop, and the mast will still be there.\n\n";
    let stacked = "MARA\nRoom one is dry.\n\nShe crosses to the window.\n\nMARA\nRoom two is not. The water comes in under the frame, down the wall and across the floor, and it has been coming in for days, by the look of the boards, and nobody said a word about it to anyone.\n\n";
    vec![
        ("1-full.fdx", fdx::write(&full)),
        ("1-tv.fdx", fdx::write(&tv())),
        ("1-minimal.fdx", MINIMAL.to_string()),
        ("plain.fdx", fdx::write(&script_of(&plain()))),
        ("4-speech-at-break.fdx", fdx::write(&at_the_break(speech, -1))),
        ("4-dual-at-break.fdx", fdx::write(&at_the_break(dual, 1))),
        ("4-contd-at-break.fdx", fdx::write(&at_the_break(stacked, -2))),
    ]
}

#[test]
fn the_stress_cases_sit_at_the_first_page_break() {
    let layout = Layout::default();
    for (name, text) in kit().into_iter().filter(|(name, _)| name.starts_with("4-")) {
        let script = fdx::parse(&text).unwrap();
        let pages = paginate(&script, &layout);
        assert_eq!(pages.page_count(), 2, "{name}");
        let cue = script.elements.iter().position(|e| e.kind == K::Character).unwrap();
        assert_eq!(pages.element_pages[cue - 1], 1, "{name}: the filler fills page 1");
        if name == "4-dual-at-break.fdx" {
            // Just too long for page 1: here the pair moves to page 2 whole; the reference app's
            // PDF shows whether it does the same.
            assert_eq!(pages.element_pages[cue], 2, "{name}");
        } else {
            let last = script.elements.len() - 1;
            assert_eq!(pages.element_pages[cue], 1, "{name}: the case starts on page 1");
            assert!(pages.pages[1].lines.iter().any(|l| l.element == Some(last)), "{name}: and ends on page 2");
        }
    }
}

#[test]
fn the_kit_reads_back() {
    for (name, text) in kit() {
        let script = fdx::parse(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(!script.elements.is_empty(), "{name}");
    }
    let plain = fdx::parse(&kit().into_iter().find(|(n, _)| *n == "plain.fdx").unwrap().1).unwrap();
    let pages = paginate(&plain, &Layout::default()).page_count();
    assert!((3..=6).contains(&pages), "plain.fdx is a few pages: {pages}");
}

#[test]
fn kit_files_are_current() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/parity");
    let write = std::env::var_os("STORYTELLER_WRITE_CHECK_FILES").is_some();
    if write {
        std::fs::create_dir_all(dir).unwrap();
    }
    for (name, text) in kit() {
        let path = format!("{dir}/{name}");
        if write {
            std::fs::write(&path, &text).unwrap();
        }
        assert_eq!(std::fs::read_to_string(&path).unwrap_or_default(), text, "{name}: rerun with STORYTELLER_WRITE_CHECK_FILES=1");
    }
}
