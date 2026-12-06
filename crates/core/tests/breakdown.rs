#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

//! Breakdown tags in Open Screenplay Format (decision 31): our section and paragraph elements
//! round-trip, a tag moved by an edit made elsewhere is found again by its words, and one whose
//! words are gone stays on its paragraph.

use storyteller_core::breakdown::Tag;
use storyteller_core::{ElementKind, Script, fountain, osf};

const SOURCE: &str =
    "INT. FIELD STATION - NIGHT\n\nMara lifts the lantern and the coat off the hook.\n\nEXT. HARBOUR - DAY\n\nTwelve fishermen mend nets.\n";

fn tagged() -> Script {
    let mut script = fountain::parse(SOURCE).unwrap();
    let lantern = script.breakdown.find_or_add("Hand props", "Lantern").unwrap();
    let coat = script.breakdown.find_or_add("Wardrobe", "Oilskin coat").unwrap();
    let fishermen = script.breakdown.find_or_add("Background", "Fishermen").unwrap();
    let smoke = script.breakdown.find_or_add("Practical effects", "Fog").unwrap();
    script.breakdown.elements.iter_mut().find(|e| e.id == fishermen).unwrap().quantity = Some(12);
    let action = script.elements.iter().position(|e| e.text.starts_with("Mara")).unwrap();
    // "lantern" and "coat" in "Mara lifts the lantern and the coat off the hook."
    script.elements[action].tags.push(Tag { element: lantern.clone(), range: Some((15, 22)) });
    script.elements[action].tags.push(Tag { element: coat, range: Some((31, 35)) });
    let harbour = script.elements.iter().position(|e| e.text.starts_with("EXT. HARBOUR")).unwrap();
    script.elements[harbour].tags.push(Tag { element: smoke, range: None });
    let nets = script.elements.iter().position(|e| e.text.starts_with("Twelve")).unwrap();
    script.elements[nets].tags.push(Tag { element: fishermen, range: Some((0, 16)) });
    script
}

#[test]
fn tags_and_elements_round_trip_and_write_back_the_same() {
    let script = tagged();
    let text = osf::write(&script);
    assert!(text.contains("<method_storyteller_breakdown last_id=\"4\">"), "{text}");
    assert!(text.contains("<method_storyteller_tag element=\"e1\" at=\"15\" length=\"7\" text=\"lantern\"/>"), "{text}");
    assert!(text.contains("quantity=\"12\""), "{text}");
    let back = osf::parse(&text).unwrap();
    assert_eq!(back.breakdown, script.breakdown);
    let tags = |s: &Script| s.elements.iter().map(|e| e.tags.clone()).collect::<Vec<_>>();
    assert_eq!(tags(&back), tags(&script));
    assert_eq!(osf::write(&back), text, "an unchanged script writes back byte for byte");

    // Each scene's breakdown: category order, then first appearance; a scene-level tag counts.
    let scenes = back.scene_indices();
    let names = |heading| back.scene_breakdown(heading).iter().map(|e| e.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(scenes[0]), ["Lantern", "Oilskin coat"]);
    assert_eq!(names(scenes[1]), ["Fishermen", "Fog"], "Background before Practical effects");
}

#[test]
fn a_tag_moved_by_an_edit_elsewhere_is_found_by_its_words() {
    let text = osf::write(&tagged());
    // Another app added words before the lantern without updating our position.
    let edited = text.replace("Mara lifts the lantern", "Mara slowly lifts the lantern");
    let back = osf::parse(&edited).unwrap();
    let action = back.elements.iter().find(|e| e.text.starts_with("Mara")).unwrap();
    assert_eq!(action.tags[0].range, Some((22, 29)), "found again by its words");
    let plain: String = action.text.chars().skip(22).take(7).collect();
    assert_eq!(plain, "lantern");

    // Words gone: the tag stays on the paragraph, tied to none of its words.
    let gone = text.replace("the lantern and ", "");
    let back = osf::parse(&gone).unwrap();
    let action = back.elements.iter().find(|e| e.text.starts_with("Mara")).unwrap();
    assert_eq!(action.tags[0], Tag { element: "e1".into(), range: None });
}

#[test]
fn edits_keep_tags_on_their_words() {
    let mut script = tagged();
    let action = script.elements.iter().position(|e| e.text.starts_with("Mara")).unwrap();
    let element = &mut script.elements[action];
    element.set_text("Mara slowly lifts the lantern and the coat off the hook.");
    assert_eq!(element.tags[0].range, Some((22, 29)));
    element.set_text("Mara slowly lifts the coat off the hook.");
    assert_eq!(element.tags[0].range, None, "its words are gone, the tag stays");
    assert!(element.tags[1].range.is_some());

    // Enter splits a paragraph: each tag goes with its words.
    let mut element = tagged().elements.remove(action);
    let mut after = storyteller_core::Element::new(ElementKind::Action, "");
    element.split_anchors(23, &mut after);
    assert_eq!(element.tags.len(), 1, "lantern stays");
    assert_eq!(after.tags, [Tag { element: "e2".into(), range: Some((8, 12)) }], "coat goes with the second part");
    // Backspace joins them back.
    element.absorb_anchors(&mut after, 23);
    assert_eq!(element.tags[1], Tag { element: "e2".into(), range: Some((31, 35)) });
}

#[test]
fn hostile_breakdown_sections_are_bounded() {
    let mut text = osf::write(&tagged());
    let many: String = (0..30_000).map(|n| format!("<element id=\"x{n}\" category=\"Other\" name=\"n{n}\"/>")).collect();
    text = text.replace("<method_storyteller_breakdown last_id=\"4\">", &format!("<method_storyteller_breakdown last_id=\"4\">{many}"));
    let back = osf::parse(&text).unwrap();
    assert!(back.breakdown.elements.len() <= storyteller_core::breakdown::MAX_BREAKDOWN);
    // A tag naming no element, or with a range past the text, does no harm.
    let odd = osf::write(&tagged()).replace("element=\"e1\" at=\"15\" length=\"7\" text=\"lantern\"", "element=\"e99\" at=\"900\" length=\"7\"");
    let back = osf::parse(&odd).unwrap();
    let action = back.elements.iter().find(|e| e.text.starts_with("Mara")).unwrap();
    assert_eq!(action.tags[0], Tag { element: "e99".into(), range: None });
    assert_eq!(back.scene_breakdown(0).len(), 1, "the unknown element is passed over");
}

/// What Storyteller 0.8.0, which knows nothing of tags, does with a tagged file: the file
/// `tagged.osf` (this test's script, as written now) was opened and saved by 0.8.0's own reader
/// and writer, at the tag `v0.8.0`, giving `tagged-saved-by-0.8.0.osf`. To redo it: check out
/// `v0.8.0`, and in its `crates/core` run `osf::parse` then `osf::write` on `tagged.osf`.
/// It changed nothing but where a line breaks, and every tag and element reads back.
#[test]
fn version_0_8_0_keeps_tags_it_cannot_show() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");
    let written = format!("{dir}/tagged.osf");
    if std::env::var_os("STORYTELLER_WRITE_CHECK_FILES").is_some() {
        std::fs::write(&written, osf::write(&tagged())).unwrap();
    }
    assert_eq!(std::fs::read_to_string(&written).unwrap(), osf::write(&tagged()), "tagged.osf is current (and 0.8.0's copy then needs redoing)");
    let saved = std::fs::read_to_string(format!("{dir}/tagged-saved-by-0.8.0.osf")).unwrap();
    let back = osf::parse(&saved).unwrap();
    let original = tagged();
    assert_eq!(back.breakdown, original.breakdown, "the elements survive");
    let tags = |s: &Script| s.elements.iter().map(|e| e.tags.clone()).collect::<Vec<_>>();
    assert_eq!(tags(&back), tags(&original), "every tag survives, on its words");
}

#[test]
fn an_id_method_schedule_would_refuse_is_renewed_and_its_tags_follow() {
    let long = "x".repeat(65);
    let text = osf::write(&tagged())
        .replace("id=\"e1\"", "id=\"lamp one\"")
        .replace("element=\"e1\"", "element=\"lamp one\"")
        .replace("id=\"e2\"", &format!("id=\"{long}\""))
        .replace("element=\"e2\"", &format!("element=\"{long}\""));
    let back = osf::parse(&text).unwrap();
    assert!(back.breakdown.elements.iter().all(|e| storyteller_core::breakdown::valid_id(&e.id)), "{:?}", back.breakdown.elements);
    let lantern = back.breakdown.find("Hand props", "Lantern").unwrap();
    assert_eq!(lantern.id, "e5", "a fresh id, past every one handed out");
    let action = back.elements.iter().find(|e| e.text.starts_with("Mara")).unwrap();
    assert_eq!(action.tags[0], Tag { element: "e5".into(), range: Some((15, 22)) }, "its tag follows");
    assert_eq!(back.scene_breakdown(0).len(), 2, "nothing lost from the scene");
    assert!(storyteller_core::breakdown::valid_id("e1") && storyteller_core::breakdown::valid_id("A-b_9"));
    assert!(
        !storyteller_core::breakdown::valid_id("") && !storyteller_core::breakdown::valid_id("a b") && !storyteller_core::breakdown::valid_id("é")
    );
}

#[test]
fn an_id_with_spaces_is_renewed_without_landing_its_tags_on_another() {
    // " e1" is a different id from e1 (Lantern), and is renewed with its tag following it.
    let text = osf::write(&tagged()).replace("id=\"e2\"", "id=\" e1\"").replace("element=\"e2\"", "element=\" e1\"");
    let back = osf::parse(&text).unwrap();
    let coat = back.breakdown.find("Wardrobe", "Oilskin coat").unwrap();
    assert_eq!(coat.id, "e5");
    let action = back.elements.iter().find(|e| e.text.starts_with("Mara")).unwrap();
    assert_eq!(action.tags[0].element, "e1", "the lantern's tag is untouched");
    assert_eq!(action.tags[1], Tag { element: "e5".into(), range: Some((31, 35)) }, "the coat's tag follows its element");
}
