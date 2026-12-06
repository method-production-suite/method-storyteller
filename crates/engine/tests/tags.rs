#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

//! Breakdown tagging through the engine (decision 31): tag words or a scene, edit and delete
//! elements, undo, the scenes file for Method Schedule, and what a save says.

use serde_json::{Map, Value, json};
use storyteller_core::fountain;
use storyteller_engine::files::{self, FileFormat};
use storyteller_engine::{Registry, Session, scenes_file};

const SCRIPT: &str = "INT. FIELD STATION - NIGHT\n\nMara lifts the **lantern** off the hook.\n\nEXT. HARBOUR - DAY\n\nTwelve fishermen mend nets.\n";

fn run(registry: &Registry, s: &mut Session, id: &str, params: Value) -> Value {
    let params: Map<String, Value> = params.as_object().cloned().unwrap_or_default();
    serde_json::to_value(registry.run(id, s, &params).unwrap_or_else(|e| panic!("{id}: {e}"))).unwrap()
}

fn fails(registry: &Registry, s: &mut Session, id: &str, params: Value) -> String {
    let params: Map<String, Value> = params.as_object().cloned().unwrap_or_default();
    registry.run(id, s, &params).err().map(|e| e.to_string()).unwrap_or_else(|| panic!("{id} should fail"))
}

#[test]
fn tag_words_and_scenes_then_edit_delete_and_undo() {
    let registry = Registry::new();
    let mut s = Session::new(fountain::parse(SCRIPT).unwrap());
    let action = s.script.elements.iter().position(|e| e.text.starts_with("Mara")).unwrap();
    let text = s.script.elements[action].text.clone();
    // Select "**lantern**" in the text as typed: the tag covers the printed word.
    let (start, end) = (text.find("**lantern").unwrap(), text.find(" off").unwrap());
    let tagged = run(&registry, &mut s, "tag.add", json!({ "index": action, "start": start, "end": end, "category": "hand props" }));
    assert_eq!(tagged["value"]["id"], "e1");
    let element = &s.script.breakdown.elements[0];
    assert_eq!((element.category.as_str(), element.name.as_str()), ("Hand props", "lantern"), "named after its words");
    assert_eq!(s.script.elements[action].tags[0].range, Some((15, 22)));

    // The same words again: the same element, one tag.
    run(&registry, &mut s, "tag.add", json!({ "index": action, "start": start, "end": end, "category": "Hand props", "name": "LANTERN" }));
    assert_eq!(s.script.breakdown.elements.len(), 1);
    assert_eq!(s.script.elements[action].tags.len(), 1);

    // A scene-level tag on the second heading, in a new category.
    let harbour = s.script.elements.iter().position(|e| e.text.starts_with("EXT. HARBOUR")).unwrap();
    run(&registry, &mut s, "tag.add", json!({ "index": harbour, "category": "Background", "name": "Fishermen" }));
    run(&registry, &mut s, "breakdown.edit", json!({ "id": "e2", "quantity": 12 }));
    let listed = run(&registry, &mut s, "breakdown.list", json!({ "index": harbour + 1 }));
    assert_eq!(listed["value"]["elements"], json!([{ "id": "e2", "category": "Background", "name": "Fishermen", "quantity": 12, "tags": 1 }]));

    // A rename keeps the id; a clash is refused.
    run(&registry, &mut s, "breakdown.edit", json!({ "id": "e1", "name": "Storm lantern" }));
    assert_eq!(s.script.breakdown.element("e1").unwrap().name, "Storm lantern");
    assert!(
        fails(&registry, &mut s, "breakdown.edit", json!({ "id": "e2", "category": "Hand props", "name": "storm lantern" })).contains("already has")
    );
    assert!(fails(&registry, &mut s, "tag.add", json!({ "index": action, "start": 3, "category": "Props" })).contains("both start and end"));
    assert!(fails(&registry, &mut s, "tag.add", json!({ "index": action, "category": "Props" })).contains("needs a name"));

    // Deleting an element takes its tags; one Undo brings both back.
    run(&registry, &mut s, "breakdown.delete", json!({ "id": "e1" }));
    assert!(s.script.breakdown.element("e1").is_none());
    assert!(s.script.elements[action].tags.is_empty());
    run(&registry, &mut s, "edit.undo", json!({}));
    assert!(s.script.breakdown.element("e1").is_some());
    assert_eq!(s.script.elements[action].tags.len(), 1);

    run(&registry, &mut s, "tag.remove", json!({ "index": action, "id": "e1" }));
    assert!(s.script.elements[action].tags.is_empty());
    assert!(s.script.breakdown.element("e1").is_some(), "removing a tag keeps the element");
}

#[test]
fn the_scenes_file_carries_each_scenes_elements() {
    let registry = Registry::new();
    let mut s = Session::new(fountain::parse(SCRIPT).unwrap());
    let harbour = s.script.elements.iter().position(|e| e.text.starts_with("EXT. HARBOUR")).unwrap();
    let nets = harbour + 1;
    run(&registry, &mut s, "tag.add", json!({ "index": nets, "start": 0, "end": 16, "category": "Background", "name": "Fishermen" }));
    run(&registry, &mut s, "breakdown.edit", json!({ "id": "e1", "quantity": 12 }));
    run(&registry, &mut s, "tag.add", json!({ "index": harbour, "category": "Practical effects", "name": "Fog" }));
    run(&registry, &mut s, "tag.add", json!({ "index": nets, "start": 22, "end": 26, "category": "Hand props", "name": "Nets" }));
    let file: Value = serde_json::from_str(&scenes_file::write(&mut s, "2026-12-05")).unwrap();
    let scenes = file["scenes"].as_array().unwrap();
    assert!(scenes[0].get("tags").is_none(), "a scene with none leaves the key out");
    assert_eq!(
        scenes[1]["tags"],
        json!([
            { "id": "e1", "category": "Background", "name": "Fishermen", "quantity": 12 },
            { "id": "e3", "category": "Hand props", "name": "Nets" },
            { "id": "e2", "category": "Practical effects", "name": "Fog" }
        ]),
        "category order, then first appearance; quantity only when more than one"
    );
}

#[test]
fn saving_where_tags_cannot_go_says_so() {
    let registry = Registry::new();
    let mut s = Session::new(fountain::parse(SCRIPT).unwrap());
    let harbour = s.script.elements.iter().position(|e| e.text.starts_with("EXT. HARBOUR")).unwrap();
    run(&registry, &mut s, "tag.add", json!({ "index": harbour, "category": "Background", "name": "Fishermen" }));
    let say = |format| files::save_warnings(&s.script, format).join("; ");
    assert!(say(FileFormat::Fountain).contains("1 breakdown tag will be left out (Fountain has no place for them)"));
    assert!(say(FileFormat::Fdx).contains("does not write .fdx tags yet"));
    assert!(!say(FileFormat::Osf).contains("tag"));
    assert!(!say(FileFormat::Mstory).contains("tag"));
}

#[test]
fn an_element_comes_off_a_whole_scene_in_one_step() {
    let registry = Registry::new();
    let mut s = Session::new(fountain::parse(SCRIPT).unwrap());
    let action = s.script.elements.iter().position(|e| e.text.starts_with("Mara")).unwrap();
    run(&registry, &mut s, "tag.add", json!({ "index": 0, "category": "Hand props", "name": "Lantern" }));
    run(&registry, &mut s, "tag.add", json!({ "index": action, "start": 17, "end": 24, "category": "Hand props", "name": "Lantern" }));
    run(&registry, &mut s, "tag.remove", json!({ "index": action, "id": "e1", "scene": true }));
    assert!(s.script.elements.iter().all(|e| e.tags.is_empty()));
    run(&registry, &mut s, "edit.undo", json!({}));
    assert_eq!(s.script.elements.iter().map(|e| e.tags.len()).sum::<usize>(), 2, "one Undo brings both back");
    assert!(fails(&registry, &mut s, "tag.remove", json!({ "index": 0, "id": "e9", "scene": true })).contains("no tag for e9"));
}

#[test]
fn tags_stay_within_the_limits_agreed_with_method_schedule() {
    let registry = Registry::new();
    let mut s = Session::new(fountain::parse(SCRIPT).unwrap());
    assert!(fails(&registry, &mut s, "tag.add", json!({ "index": 0, "category": " cast ", "name": "Mara" })).contains("character cues"));
    run(&registry, &mut s, "tag.add", json!({ "index": 0, "category": "Hand props", "name": "A\nlamp" }));
    assert_eq!(s.script.breakdown.elements[0].name, "A lamp");
    assert!(fails(&registry, &mut s, "breakdown.edit", json!({ "id": "e1", "quantity": 10_000 })).contains("at most 9999"));
    assert!(fails(&registry, &mut s, "breakdown.edit", json!({ "id": "e1", "category": "Cast" })).contains("character cues"));
    run(&registry, &mut s, "breakdown.edit", json!({ "id": "e1", "quantity": 9999 }));
    // A file edited by hand can still hold anything: the export keeps to the limits.
    s.script.breakdown.elements[0].quantity = Some(50_000);
    s.script.breakdown.elements[0].name = "x".repeat(300);
    let file: Value = serde_json::from_str(&scenes_file::write(&mut s, "2026-12-05")).unwrap();
    let tag = &file["scenes"][0]["tags"][0];
    assert_eq!(tag["quantity"], 9999);
    assert_eq!(tag["name"].as_str().unwrap().chars().count(), 100);
}
