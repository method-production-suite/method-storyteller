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

/// Writes the tagged script for the one-off check against 0.8.0's reader (see the PR).
#[test]
#[ignore = "writes a file for a manual compatibility check"]
fn write_tagged_file_for_the_old_reader() {
    let path = std::env::var("STORYTELLER_TAGGED_OUT").unwrap();
    std::fs::write(path, osf::write(&tagged())).unwrap();
}

/// Reads back what the old reader wrote: every tag and element survived.
#[test]
#[ignore = "reads a file from the manual compatibility check"]
fn read_back_what_the_old_reader_wrote() {
    let text = std::fs::read_to_string(std::env::var("STORYTELLER_TAGGED_BACK").unwrap()).unwrap();
    let back = osf::parse(&text).unwrap();
    let original = tagged();
    assert_eq!(back.breakdown, original.breakdown);
    let tags = |s: &Script| s.elements.iter().map(|e| e.tags.clone()).collect::<Vec<_>>();
    assert_eq!(tags(&back), tags(&original));
    println!("0.8.0 kept every tag and element");
}
