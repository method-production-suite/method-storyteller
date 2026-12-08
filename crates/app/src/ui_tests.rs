//! The app driven offscreen by egui_kittest: no window, settings in memory only.

use std::io::Write;

use craft_settings::Location;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::StorytellerApp;

fn harness(script: &str) -> (Harness<'static, StorytellerApp>, tempfile::NamedTempFile) {
    let mut file = tempfile::Builder::new().suffix(".fountain").tempfile().expect("temp file");
    file.write_all(script.as_bytes()).expect("write script");
    let path = file.path().to_path_buf();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .with_max_steps(64)
        .build_eframe(move |cc| StorytellerApp::without_menu(cc, Some(path), None, Location::Memory, Default::default()));
    harness.run_steps(3);
    (harness, file)
}

fn open_go_to(harness: &mut Harness<'static, StorytellerApp>) {
    harness.state_mut().queued.push("app.go_to".into());
    harness.run_steps(3);
    assert!(harness.state().go_to.is_some(), "the Go To dialog opens");
}

const SCRIPT: &str = "INT. A - DAY #4#\n\nOne.\n\nEXT. B - NIGHT #4A#\n\nTwo.\n\nINT. C - DAY #5#\n\nThree.\n";

#[test]
fn go_to_a_scene_by_number() {
    let (mut harness, _file) = harness(SCRIPT);
    open_go_to(&mut harness);
    if let Some(draft) = harness.state_mut().go_to.as_mut() {
        draft.text = "4a".into();
    }
    harness.get_by_label("Go").click();
    harness.run_steps(3);
    assert!(harness.state().go_to.is_none(), "the dialog closes on success");
    assert_eq!(harness.state().session.caret.element, 2);
}

#[test]
fn go_to_explains_a_missing_page_and_closes_on_escape() {
    let (mut harness, _file) = harness(SCRIPT);
    open_go_to(&mut harness);
    if let Some(draft) = harness.state_mut().go_to.as_mut() {
        draft.mode = super::GoToMode::Page;
        draft.text = "99".into();
    }
    harness.get_by_label("Go").click();
    harness.run_steps(3);
    let error = harness.state().go_to.as_ref().and_then(|d| d.error.clone()).unwrap_or_default();
    assert_eq!(error, "There is no page 99 (the script has 1).");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(harness.state().go_to.is_none(), "Escape closes the dialog");
}

const FIND_SCRIPT: &str = "INT. HUT - DAY\n\nNora taps the glass. Nora waits.\n\nNORA\nThe glass is still.\n";

#[test]
fn find_steps_through_matches_and_highlights_them() {
    let (mut harness, _file) = harness(FIND_SCRIPT);
    harness.state_mut().queued.push("app.find".into());
    harness.run_steps(3);
    if let Some(bar) = harness.state_mut().find.as_mut() {
        bar.text = "glass".into();
    }
    harness.run_steps(3);
    let state = harness.state();
    assert_eq!(state.editor.highlight, Some((1, 14, 19)), "typing finds the first match");
    assert_eq!(state.find.as_ref().map(|b| b.status.as_str()), Some("1 of 2"));
    harness.get_by_label("›").click();
    harness.run_steps(3);
    assert_eq!(harness.state().editor.highlight, Some((3, 4, 9)));
    harness.get_by_label("›").click();
    harness.run_steps(3);
    assert_eq!(harness.state().editor.highlight, Some((1, 14, 19)), "Next wraps to the top");
    harness.get_by_label("‹").click();
    harness.run_steps(3);
    assert_eq!(harness.state().editor.highlight, Some((3, 4, 9)), "Previous wraps to the end");
}

#[test]
fn replace_one_then_all_and_undo_all_at_once() {
    let (mut harness, _file) = harness(FIND_SCRIPT);
    harness.state_mut().queued.push("app.find".into());
    harness.run_steps(3);
    if let Some(bar) = harness.state_mut().find.as_mut() {
        bar.text = "nora".into();
        bar.replacement = "Emma".into();
    }
    harness.run_steps(3);
    harness.get_by_label("Replace").click();
    harness.run_steps(3);
    assert_eq!(harness.state().session.script.elements[1].text, "Emma taps the glass. Nora waits.");
    assert_eq!(harness.state().editor.highlight, Some((1, 21, 25)), "Replace moves on to the next match");
    harness.get_by_label("Replace All").click();
    harness.run_steps(3);
    let script = &harness.state().session.script;
    assert_eq!(script.elements[1].text, "Emma taps the glass. Emma waits.");
    assert_eq!(script.elements[2].text, "EMMA", "a cue stays in capitals");
    assert_eq!(harness.state().find.as_ref().map(|b| b.status.as_str()), Some("Replaced 2 matches"));
    harness.state_mut().queued.push("edit.undo".into());
    harness.run_steps(3);
    let script = &harness.state().session.script;
    assert_eq!(script.elements[1].text, "Emma taps the glass. Nora waits.", "one Undo reverses Replace All");
    assert_eq!(script.elements[2].text, "NORA");
}

#[test]
fn rename_character_from_the_dialog() {
    let (mut harness, _file) = harness(FIND_SCRIPT);
    // The caret in the cue picks that character.
    harness.state_mut().editor.pending_focus = Some((2, 0));
    harness.run_steps(3);
    harness.state_mut().queued.push("app.rename_character".into());
    harness.run_steps(3);
    assert_eq!(harness.state().rename.as_ref().map(|d| d.from.as_str()), Some("NORA"));
    if let Some(draft) = harness.state_mut().rename.as_mut() {
        draft.to = "Emma".into();
        draft.everywhere = true;
    }
    harness.get_by_label("Rename").click();
    harness.run_steps(3);
    let state = harness.state();
    assert!(state.rename.is_none(), "the dialog closes");
    assert_eq!(state.session.script.elements[2].text, "EMMA");
    assert_eq!(state.session.script.elements[1].text, "Emma taps the glass. Emma waits.");
    assert_eq!(state.status, "Renamed NORA in 1 cue and 2 mentions");
}

#[test]
fn rename_character_explains_an_empty_name() {
    let (mut harness, _file) = harness(FIND_SCRIPT);
    harness.state_mut().queued.push("app.rename_character".into());
    harness.run_steps(3);
    harness.get_by_label("Rename").click();
    harness.run_steps(3);
    let error = harness.state().rename.as_ref().and_then(|d| d.error.clone());
    assert_eq!(error.as_deref(), Some("The new name is empty."));
}

#[test]
fn escape_closes_the_find_bar() {
    let (mut harness, _file) = harness(FIND_SCRIPT);
    harness.state_mut().queued.push("app.find".into());
    harness.run_steps(3);
    if let Some(bar) = harness.state_mut().find.as_mut() {
        bar.text = "glass".into();
    }
    harness.run_steps(3);
    assert!(harness.state().editor.highlight.is_some());
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(harness.state().find.is_none(), "Escape in the find field closes the bar");
    assert!(harness.state().editor.highlight.is_none());
}

#[test]
fn an_edit_or_undo_drops_a_stale_highlight() {
    let (mut harness, _file) = harness(FIND_SCRIPT);
    harness.state_mut().queued.push("app.find".into());
    harness.run_steps(3);
    if let Some(bar) = harness.state_mut().find.as_mut() {
        bar.text = "glass".into();
        bar.replacement = "window".into();
    }
    harness.run_steps(3);
    assert_eq!(harness.state().editor.highlight, Some((1, 14, 19)));
    // Replace All leaves no match, and Undo brings the text back; neither keeps an old highlight.
    harness.get_by_label("Replace All").click();
    harness.run_steps(3);
    assert!(harness.state().editor.highlight.is_none());
    harness.state_mut().queued.push("edit.undo".into());
    harness.run_steps(3);
    assert!(harness.state().editor.highlight.is_none());
    // An edit under the match.
    harness.get_by_label("›").click();
    harness.run_steps(3);
    let Some((element, ..)) = harness.state().editor.highlight else { panic!("Next finds a match again after Undo") };
    let params: serde_json::Map<String, serde_json::Value> =
        serde_json::json!({ "index": element, "text": "No match here now." }).as_object().cloned().unwrap_or_default();
    let state = harness.state_mut();
    let _ = state.registry.run("element.set_text", &mut state.session, &params);
    harness.run_steps(3);
    assert!(harness.state().editor.highlight.is_none(), "an edit under the match drops it");
}

#[test]
fn rename_onto_another_character_asks_to_merge() {
    let script = "INT. HUT - DAY\n\nNORA\nHello.\n\nEMMETT\nHi.\n";
    let (mut harness, _file) = harness(script);
    harness.state_mut().editor.pending_focus = Some((1, 0));
    harness.run_steps(3);
    harness.state_mut().queued.push("app.rename_character".into());
    harness.run_steps(3);
    if let Some(draft) = harness.state_mut().rename.as_mut() {
        draft.to = "Emmett".into();
    }
    harness.get_by_label("Rename").click();
    harness.run_steps(3);
    let error = harness.state().rename.as_ref().and_then(|d| d.error.clone());
    assert_eq!(error.as_deref(), Some("EMMETT is already a character. Merge NORA into EMMETT?"));
    assert_eq!(harness.state().session.script.elements[1].text, "NORA", "nothing changes before the writer agrees");
    harness.get_by_label("Merge").click();
    harness.run_steps(3);
    assert!(harness.state().rename.is_none());
    assert_eq!(harness.state().session.script.elements[1].text, "EMMETT");
}

#[test]
fn with_nothing_to_open_the_sample_is_shown_unsaved() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .with_max_steps(64)
        .build_eframe(|cc| StorytellerApp::without_menu(cc, None, None, Location::Memory, Default::default()));
    harness.run_steps(3);
    let app = harness.state();
    assert!(app.showing_sample(), "the sample opens");
    assert!(app.session.path.is_none(), "with no path, so Save never writes the bundled file");
    assert!(!app.session.dirty);
    assert!(app.session.script.elements.len() > 1000, "the whole of Field Station");
    assert_eq!(app.display_title(), "Field Station (sample)");
    assert_eq!(app.status, super::sample::SAMPLE_LINE);
    assert!(app.prefs.get().general.sample_seen, "shown once");
    assert!(app.prefs.get().view.check_spelling, "with checking on");
    assert!(
        app.editor.misspelled.is_empty(),
        "the showcase opens with no spelling underlines: {:?}",
        app.editor.misspelled.keys().take(5).collect::<Vec<_>>()
    );
    // A new script takes the sample's title and its line away.
    harness.state_mut().queued.push("file.new".into());
    harness.run_steps(3);
    assert_eq!(harness.state().display_title(), "Untitled");
    assert!(harness.state().status.is_empty(), "the sample's line goes with it: {:?}", harness.state().status);
}

#[test]
fn help_opens_the_sample_any_time() {
    let (mut harness, _file) = harness(SCRIPT);
    assert!(!harness.state().showing_sample(), "a file given at launch opens instead of the sample");
    assert!(harness.state().prefs.get().general.sample_seen, "and retires the first-launch sample unshown");
    harness.state_mut().queued.push("help.open_sample".into());
    harness.run_steps(3);
    assert!(harness.state().showing_sample(), "Help > Open Sample Script");
    assert!(harness.state().session.path.is_none());
}

#[test]
fn select_all_selects_the_script_and_the_edit_menu_lists_the_clipboard() {
    let (mut harness, _file) = harness(SCRIPT);
    harness.state_mut().editor.pending_focus = Some((1, 0));
    harness.run_steps(3);
    harness.state_mut().queued.push("app.select_all".into());
    harness.run_steps(3);
    let last = harness.state().session.script.elements.len() - 1;
    let (from, to) = harness.state().editor.span.expect("a selection").ordered();
    assert_eq!((from.element, from.offset), (0, 0), "from the start of the script");
    assert_eq!((to.element, to.offset), (last, "Three.".len()), "to its end");
    let id = egui::Id::unique(("storyteller.element", 1));
    assert!(harness.ctx.memory(|m| m.has_focus(id)), "and the paragraph keeps the keyboard");
    let labels: Vec<String> = harness.state().menu_entries("Edit").into_iter().map(|e| e.label).collect();
    for wanted in ["Cut", "Copy", "Paste", "Select All"] {
        assert!(labels.iter().any(|l| l == wanted), "Edit has {wanted}: {labels:?}");
    }
    assert!(
        harness
            .state()
            .menu_entries("Edit")
            .iter()
            .filter(|e| ["app.cut", "app.copy", "app.paste", "app.select_all"].contains(&e.id.as_str()))
            .all(|e| e.shortcut.is_none()),
        "the keys stay with the text fields"
    );
}

#[test]
fn edit_cut_from_the_window_menu_cuts_the_selection() {
    let (mut harness, _file) = harness(SCRIPT);
    harness.state_mut().editor.pending_focus = Some((1, 0));
    harness.run_steps(3);
    harness.state_mut().queued.push("app.select_all".into());
    harness.run_steps(3);
    // Through the menu drawn in the window, as on Linux and Windows: the click takes the focus.
    harness.get_by_label("Edit").click();
    harness.run_steps(2);
    // The item shows its key beside the label (Cut ⌘X), so match the label's start.
    harness.get_by_label_contains("Cut").click();
    harness.run_steps(4);
    let elements = &harness.state().session.script.elements;
    assert_eq!(elements.len(), 1, "the selected script is cut, leaving one empty paragraph");
    assert_eq!(elements[0].text, "");
    let id = egui::Id::unique(("storyteller.element", 0));
    assert!(harness.ctx.memory(|m| m.has_focus(id)), "and it has the keyboard");
}

const SPELL_SCRIPT: &str = "INT. HUT - DAY\n\nNora taps the glsas. The seismograf is still.\n\nNORA\nOkay.\n";

#[test]
fn misspelled_words_are_underlined() {
    let (harness, _file) = harness(SPELL_SCRIPT);
    let marks = harness.state().editor.misspelled.get(&1).cloned().unwrap_or_default();
    let text = &harness.state().session.script.elements[1].text;
    let words: Vec<&str> = marks.iter().map(|&(s, e)| &text[s..e]).collect();
    assert_eq!(words, ["glsas", "seismograf"]);
    assert!(!harness.state().editor.misspelled.contains_key(&2), "a cue's name is known");
}

#[test]
fn the_spelling_dialog_changes_ignores_and_learns() {
    let (mut harness, _file) = harness(SPELL_SCRIPT);
    harness.state_mut().queued.push("app.spelling".into());
    harness.run_steps(3);
    let current = harness.state().spelling.as_ref().and_then(|d| d.current.clone()).map(|c| c.3);
    assert_eq!(current.as_deref(), Some("glsas"));
    assert_eq!(harness.state().spelling.as_ref().map(|d| d.change_to.clone()).as_deref(), Some("glass"));
    harness.get_by_label("Change").click();
    harness.run_steps(3);
    assert_eq!(harness.state().session.script.elements[1].text, "Nora taps the glass. The seismograf is still.");
    assert_eq!(harness.state().spelling.as_ref().and_then(|d| d.current.clone()).map(|c| c.3).as_deref(), Some("seismograf"));
    harness.get_by_label("Learn").click();
    harness.run_steps(3);
    assert_eq!(harness.state().prefs.get().general.learned_words, ["seismograf"], "learned words are kept in settings");
    assert_eq!(harness.state().spelling.as_ref().map(|d| d.status.clone()).as_deref(), Some("No misspellings."));
    assert!(harness.state().editor.misspelled.is_empty(), "nothing left to underline");
}

#[test]
fn enter_in_change_to_changes_and_ignore_is_kept_with_the_script() {
    let (mut harness, _file) = harness(SPELL_SCRIPT);
    harness.state_mut().queued.push("app.spelling".into());
    harness.run_steps(3);
    // The dialog takes the keyboard: Enter in Change to is Change.
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(harness.state().session.script.elements[1].text, "Nora taps the glass. The seismograf is still.");
    let dirty_after_change = harness.state().session.dirty;
    assert!(dirty_after_change, "Change edits the script");
    harness.state_mut().session.dirty = false;
    harness.get_by_label("Ignore").click();
    harness.run_steps(3);
    assert!(harness.state().session.dirty, "Ignore is kept with the script, so there is something to save");
    assert_eq!(harness.state().spelling.as_ref().map(|d| d.status.clone()).as_deref(), Some("No misspellings."));
}

#[test]
fn the_word_being_typed_is_not_underlined_yet() {
    let (mut harness, _file) = harness(SPELL_SCRIPT);
    let end = SPELL_SCRIPT.lines().nth(2).map(|l| l.find("glsas").unwrap_or(0) + "glsas".len()).unwrap_or(0);
    harness.state_mut().session.caret = storyteller_engine::Caret { element: 1, offset: end };
    harness.run_steps(1);
    let marks = harness.state().editor.misspelled.get(&1).cloned().unwrap_or_default();
    let text = &harness.state().session.script.elements[1].text;
    let words: Vec<&str> = marks.iter().map(|&(s, e)| &text[s..e]).collect();
    assert_eq!(words, ["seismograf"], "the caret is at the end of glsas");
}

#[test]
fn open_sample_at_start() {
    // --check-for-updates is covered in sample.rs without running it: here it would reach the
    // network.
    let flags = super::StartFlags { open_sample: true, check_for_updates: false };
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .with_max_steps(64)
        .build_eframe(move |cc| StorytellerApp::without_menu(cc, None, None, Location::Memory, flags));
    harness.run_steps(3);
    assert!(harness.state().showing_sample(), "--open-sample opens the sample");
}

#[test]
fn a_scene_in_the_navigator_jumps_to_its_action() {
    let script = "INT. A - DAY\n\nOne.\n\nEXT. B - NIGHT\n\nNORA\nHello.\n\nShe waits.\n\nINT. C - DAY\n\nNORA\nOnly talk.\n\nINT. D - DAY\n";
    let (mut harness, _file) = harness(script);
    harness.state_mut().prefs.update(|p| p.view.navigator = true);
    harness.run_steps(3);
    let caret_after = |harness: &mut Harness<'static, StorytellerApp>, n: usize| {
        // The navigator paints its rows, so click a row where the app's own registry puts it.
        let id = format!("navigator.scene.{n}");
        let pos = harness.state().automation.find(&id).map(|w| w.rect.center()).unwrap_or_else(|| panic!("{id} is on screen"));
        let press = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        harness.input_mut().events.extend([egui::Event::PointerMoved(pos), press(true)]);
        harness.step();
        harness.input_mut().events.push(press(false));
        harness.run_steps(4);
        harness.state().session.caret.element
    };
    let elements = |h: &Harness<'static, StorytellerApp>| h.state().session.script.elements.iter().map(|e| e.text.clone()).collect::<Vec<_>>();
    let texts = elements(&harness);
    let at = |text: &str| texts.iter().position(|t| t == text).unwrap_or(usize::MAX);
    assert_eq!(caret_after(&mut harness, 1), at("She waits."), "past the dialogue, to the scene's action");
    assert_eq!(caret_after(&mut harness, 0), at("One."));
    assert_eq!(caret_after(&mut harness, 2), at("NORA").max(at("Only talk.") - 1), "a scene with no action: the first line under the heading");
    assert_eq!(caret_after(&mut harness, 3), at("INT. D - DAY"), "an empty scene: its heading");
    let focused = harness.state().editor.focused;
    assert_eq!(focused, Some(at("INT. D - DAY")), "and the editor has the keyboard there");
    // Typing after a click goes straight into the scene's action.
    let waits = caret_after(&mut harness, 1);
    harness.input_mut().events.push(egui::Event::Text("Rain. ".into()));
    harness.run_steps(3);
    assert_eq!(harness.state().session.script.elements[waits].text, "Rain. She waits.");
}

#[test]
fn pasting_screenplay_text_into_a_line_makes_elements() {
    let (mut harness, _file) = harness("INT. HUT - DAY\n\nShe waits.\n");
    harness.state_mut().editor.pending_focus = Some((1, 0));
    harness.run_steps(3);
    harness.input_mut().events.push(egui::Event::Paste("EXT. RIDGE - DAWN\n\nNORA\nIt held.\n\n".into()));
    harness.run_steps(4);
    let kinds: Vec<storyteller_core::ElementKind> = harness.state().session.script.elements.iter().map(|e| e.kind).collect();
    use storyteller_core::ElementKind as K;
    assert_eq!(
        kinds,
        [K::SceneHeading, K::SceneHeading, K::Character, K::Dialogue, K::Action],
        "pasted at the start of the line: the elements, then the line"
    );
    assert_eq!(harness.state().session.script.elements[4].text, "She waits.");
    assert_eq!(harness.state().status, "Pasted 3 elements");
    // A paste within one paragraph stays an ordinary paste.
    harness.state_mut().editor.pending_focus = Some((4, 0));
    harness.run_steps(3);
    harness.input_mut().events.push(egui::Event::Paste("Still ".into()));
    harness.run_steps(3);
    assert_eq!(harness.state().session.script.elements[4].text, "Still She waits.");
    assert_eq!(harness.state().session.script.elements.len(), 5);
}

const RANGE_SCRIPT: &str = "INT. HUT - DAY\n\nShe waits.\n\nNORA\nIt held.\n\nRain falls.\n";

/// Copies through the input, as ⌘C does, and returns what reached the clipboard.
fn copy_event(harness: &mut Harness<'static, StorytellerApp>) -> Vec<String> {
    harness.input_mut().events.push(egui::Event::Copy);
    harness.step();
    harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|c| if let egui::OutputCommand::CopyText(t) = c { Some(t.clone()) } else { None })
        .collect()
}

fn press(harness: &mut Harness<'static, StorytellerApp>, key: egui::Key, modifiers: egui::Modifiers) {
    harness.input_mut().events.push(egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers });
    harness.run_steps(2);
}

/// The middle of element `index`'s text on screen.
fn field_centre(harness: &Harness<'static, StorytellerApp>, index: usize) -> egui::Pos2 {
    harness.state().editor.field_rect(index).expect("drawn").center()
}

fn pointer(harness: &mut Harness<'static, StorytellerApp>, at: egui::Pos2, pressed: Option<bool>, modifiers: egui::Modifiers) {
    harness.input_mut().events.push(egui::Event::ModifiersChanged(modifiers));
    harness.input_mut().events.push(egui::Event::PointerMoved(at));
    if let Some(pressed) = pressed {
        harness.input_mut().events.push(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers });
    }
    harness.run_steps(2);
}

#[test]
fn shift_arrows_cross_paragraphs_and_copy_keeps_element_types() {
    use storyteller_core::ElementKind as K;
    let (mut harness, _file) = harness(RANGE_SCRIPT);
    harness.state_mut().editor.pending_focus = Some((1, "She ".len()));
    harness.run_steps(3);
    // Over the end of "She waits.", into the cue, and on to the dialogue.
    for _ in 0.."waits.".len() {
        press(&mut harness, egui::Key::ArrowRight, egui::Modifiers::SHIFT);
    }
    assert!(harness.state().editor.span.is_none(), "still inside one paragraph");
    press(&mut harness, egui::Key::ArrowRight, egui::Modifiers::SHIFT);
    assert!(harness.state().editor.span.is_some(), "over the edge");
    press(&mut harness, egui::Key::ArrowDown, egui::Modifiers::SHIFT);
    let (_, to) = harness.state().editor.span.expect("a selection").ordered();
    assert_eq!(to.element, 3, "Shift+Down moves on a row: {to:?}");
    let copied = copy_event(&mut harness);
    assert_eq!(copied.len(), 1, "one copy: {copied:?}");
    assert!(copied[0].contains("waits.") && copied[0].contains("NORA") && !copied[0].contains("She"), "{copied:?}");
    // Pasted back on an empty line, the same types, the cut cue and dialogue included.
    let end = harness.state().session.script.elements.len() - 1;
    harness.state_mut().editor.span = None;
    harness.state_mut().editor.pending_focus = Some((end, 0));
    harness.run_steps(3);
    harness.input_mut().events.push(egui::Event::Paste(copied[0].clone()));
    harness.run_steps(4);
    let kinds: Vec<K> = harness.state().session.script.elements.iter().skip(end).map(|e| e.kind).collect();
    assert_eq!(&kinds[..3], [K::Action, K::Character, K::Dialogue], "{kinds:?}");
}

#[test]
fn words_cut_and_pasted_inside_a_paragraph_stay_in_it() {
    let (mut harness, _file) = harness(RANGE_SCRIPT);
    let text = |harness: &Harness<'static, StorytellerApp>| harness.state().session.script.elements[1].text.clone();
    harness.state_mut().editor.pending_focus = Some((1, 0));
    harness.run_steps(3);
    harness.input_mut().events.push(egui::Event::Text("Then ".into()));
    harness.run_steps(3);
    harness.state_mut().editor.pending_focus = Some((1, 0));
    harness.run_steps(3);
    for _ in 0.."Then ".len() {
        press(&mut harness, egui::Key::ArrowRight, egui::Modifiers::SHIFT);
    }
    harness.input_mut().events.push(egui::Event::Cut);
    harness.step();
    let commands = harness.output().platform_output.commands.clone();
    let cut = commands.into_iter().find_map(|c| if let egui::OutputCommand::CopyText(t) = c { Some(t) } else { None });
    assert_eq!(cut.as_deref(), Some("Then "));
    harness.run_steps(3);
    assert_eq!(text(&harness), "She waits.");
    harness.state_mut().editor.pending_focus = Some((1, "She ".len()));
    harness.run_steps(3);
    harness.input_mut().events.push(egui::Event::Paste("Then ".into()));
    harness.run_steps(3);
    assert_eq!(text(&harness), "She Then waits.");
    harness.input_mut().events.push(egui::Event::Text("x".into()));
    harness.run_steps(3);
    // The typing, the paste, the cut and the first typing each undo alone.
    for left in ["She Then waits.", "She waits.", "Then She waits.", "She waits."] {
        harness.state_mut().queued.push("edit.undo".into());
        harness.run_steps(3);
        assert_eq!(text(&harness), left);
    }
}

/// Without this feature egui keeps a clipboard of its own, and nothing is copied to or pasted from
/// any other app.
#[test]
fn the_build_has_the_system_clipboard() {
    let manifest = include_str!("../../../Cargo.toml");
    let eframe = manifest.lines().find(|line| line.starts_with("eframe = ")).expect("eframe");
    assert!(eframe.contains("\"clipboard\""), "{eframe}");
}

#[test]
fn back_inside_one_paragraph_the_field_has_the_selection() {
    let (mut harness, _file) = harness(RANGE_SCRIPT);
    harness.state_mut().editor.pending_focus = Some((1, "She waits.".len()));
    harness.run_steps(3);
    press(&mut harness, egui::Key::ArrowRight, egui::Modifiers::SHIFT);
    assert!(harness.state().editor.span.is_some());
    press(&mut harness, egui::Key::ArrowLeft, egui::Modifiers::SHIFT);
    assert!(harness.state().editor.span.is_none(), "the ends are in one paragraph again");
}

#[test]
fn typing_over_a_selection_replaces_it_in_one_undo() {
    let (mut harness, _file) = harness(RANGE_SCRIPT);
    harness.state_mut().editor.pending_focus = Some((1, "She ".len()));
    harness.run_steps(3);
    let edits = harness.state().session.edits();
    harness.state_mut().editor.span = None;
    press(&mut harness, egui::Key::ArrowRight, egui::Modifiers::NONE);
    pointer_free_span(&mut harness, (1, 4), (3, 3));
    harness.input_mut().events.push(egui::Event::Text("runs. Still ".into()));
    harness.run_steps(4);
    let elements = &harness.state().session.script.elements;
    assert_eq!(elements.len(), 3, "the cue is gone and the dialogue joined");
    assert_eq!(elements[1].text, "She runs. Still held.");
    assert!(harness.state().editor.span.is_none(), "and the selection is over");
    assert!(harness.state().session.edits() > edits);
    harness.state_mut().queued.push("edit.undo".into());
    harness.run_steps(3);
    assert_eq!(harness.state().session.script.elements.len(), 5, "one Undo brings it all back");
    assert_eq!(harness.state().session.script.elements[3].text, "It held.");
}

/// Selects through the same path as Shift+arrows, from `anchor` to `head`.
fn pointer_free_span(harness: &mut Harness<'static, StorytellerApp>, anchor: (usize, usize), head: (usize, usize)) {
    harness.state_mut().editor.pending_focus = Some(head);
    harness.run_steps(3);
    let app = harness.state_mut();
    let edits = app.session.edits();
    app.editor.span = Some(super::editor::Span::between(
        storyteller_engine::Caret { element: anchor.0, offset: anchor.1 },
        storyteller_engine::Caret { element: head.0, offset: head.1 },
        edits,
    ));
    harness.run_steps(2);
}

#[test]
fn backspace_cut_and_arrows_with_a_selection() {
    let (mut harness, _file) = harness(RANGE_SCRIPT);
    pointer_free_span(&mut harness, (1, 4), (3, 3));
    // An arrow collapses it to its start, and takes nothing out.
    press(&mut harness, egui::Key::ArrowLeft, egui::Modifiers::NONE);
    assert!(harness.state().editor.span.is_none());
    assert_eq!(harness.state().session.script.elements.len(), 5);
    assert_eq!((harness.state().session.caret.element, harness.state().session.caret.offset), (1, 4));
    pointer_free_span(&mut harness, (1, 4), (3, 3));
    press(&mut harness, egui::Key::Backspace, egui::Modifiers::NONE);
    assert_eq!(harness.state().session.script.elements[1].text, "She held.");
    assert_eq!(harness.state().session.script.elements.len(), 3);
    harness.state_mut().queued.push("edit.undo".into());
    harness.run_steps(3);
    pointer_free_span(&mut harness, (3, 3), (1, 4));
    harness.input_mut().events.push(egui::Event::Cut);
    harness.step();
    let copied: Vec<String> = harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|c| if let egui::OutputCommand::CopyText(t) = c { Some(t.clone()) } else { None })
        .collect();
    assert_eq!(copied.len(), 1, "Cut copies, whichever way it was selected");
    harness.run_steps(3);
    assert_eq!(harness.state().session.script.elements[1].text, "She held.");
}

#[test]
fn dragging_from_one_paragraph_into_another_selects_across() {
    let (mut harness, _file) = harness(RANGE_SCRIPT);
    let start = field_centre(&harness, 1);
    let end = field_centre(&harness, 3);
    pointer(&mut harness, start, None, egui::Modifiers::NONE);
    pointer(&mut harness, start, Some(true), egui::Modifiers::NONE);
    assert!(harness.state().editor.span.is_none(), "a press alone selects nothing");
    pointer(&mut harness, end, None, egui::Modifiers::NONE);
    let (from, to) = harness.state().editor.span.expect("the drag selects across").ordered();
    assert_eq!((from.element, to.element), (1, 3));
    pointer(&mut harness, end, Some(false), egui::Modifiers::NONE);
    assert!(harness.state().editor.span.is_some(), "and it stays when the button comes up");
    // A plain click ends it.
    pointer(&mut harness, start, Some(true), egui::Modifiers::NONE);
    pointer(&mut harness, start, Some(false), egui::Modifiers::NONE);
    assert!(harness.state().editor.span.is_none());
}

#[test]
fn shift_click_in_another_paragraph_selects_to_there() {
    let (mut harness, _file) = harness(RANGE_SCRIPT);
    harness.state_mut().editor.pending_focus = Some((1, 4));
    harness.run_steps(3);
    let end = field_centre(&harness, 3);
    pointer(&mut harness, end, None, egui::Modifiers::SHIFT);
    pointer(&mut harness, end, Some(true), egui::Modifiers::SHIFT);
    pointer(&mut harness, end, Some(false), egui::Modifiers::SHIFT);
    let (from, to) = harness.state().editor.span.expect("a selection").ordered();
    assert_eq!((from.element, from.offset, to.element), (1, 4, 3));
}

#[test]
fn the_find_bar_keeps_what_is_typed_there() {
    let (mut harness, _file) = harness(RANGE_SCRIPT);
    pointer_free_span(&mut harness, (1, 4), (3, 3));
    harness.state_mut().queued.push("app.find".into());
    harness.run_steps(3);
    harness.input_mut().events.push(egui::Event::Text("x".into()));
    harness.run_steps(2);
    assert_eq!(harness.state().session.script.elements.len(), 5, "the selection is untouched");
    assert_eq!(harness.state().find.as_ref().map(|bar| bar.text.as_str()), Some("x"), "and the bar has the letter");
}

#[test]
fn dragging_a_scene_in_the_navigator_moves_it() {
    let (mut harness, _file) = harness("INT. A - DAY\n\nOne.\n\nEXT. B - DAY\n\nTwo.\n\nINT. C - DAY\n\nThree.\n");
    let row =
        |harness: &Harness<'static, StorytellerApp>, n: usize| harness.state().automation.find(&format!("navigator.scene.{n}")).expect("a row").rect;
    let (c, a) = (row(&harness, 2), row(&harness, 0));
    let (from, to) = (c.center(), egui::pos2(a.center().x, a.top() + 1.0));
    pointer(&mut harness, from, None, egui::Modifiers::NONE);
    pointer(&mut harness, from, Some(true), egui::Modifiers::NONE);
    pointer(&mut harness, from + egui::vec2(0.0, -8.0), None, egui::Modifiers::NONE);
    pointer(&mut harness, to, None, egui::Modifiers::NONE);
    assert_eq!(harness.state().session.script.elements[0].text, "INT. A - DAY", "nothing moves until it is dropped");
    pointer(&mut harness, to, Some(false), egui::Modifiers::NONE);
    harness.run_steps(2);
    let texts: Vec<&str> = harness.state().session.script.elements.iter().map(|e| e.text.as_str()).collect();
    assert_eq!(texts, ["INT. C - DAY", "Three.", "INT. A - DAY", "One.", "EXT. B - DAY", "Two."]);
    assert_eq!(harness.state().status, "Moved the scene");
    harness.state_mut().queued.push("edit.undo".into());
    harness.run_steps(3);
    assert_eq!(harness.state().session.script.elements[0].text, "INT. A - DAY", "one Undo");
    // A click on a row still goes to the scene, and moves nothing.
    let at = row(&harness, 1).center();
    pointer(&mut harness, at, None, egui::Modifiers::NONE);
    pointer(&mut harness, at, Some(true), egui::Modifiers::NONE);
    pointer(&mut harness, at, Some(false), egui::Modifiers::NONE);
    harness.run_steps(2);
    assert_eq!(harness.state().session.script.elements[2].text, "EXT. B - DAY");
    assert_eq!(harness.state().session.caret.element, 3, "into the scene's action");
}

#[test]
fn add_a_bookmark_then_go_to_it() {
    let (mut harness, _file) = harness(RANGE_SCRIPT);
    harness.state_mut().editor.pending_focus = Some((3, 0));
    harness.run_steps(3);
    harness.state_mut().queued.push("app.add_bookmark".into());
    harness.run_steps(3);
    harness.get_by_role_and_label(egui::accesskit::Role::Button, "Add").click();
    harness.run_steps(3);
    assert!(harness.state().bookmark.as_ref().is_some_and(|d| d.error.is_some()), "a name is needed");
    harness.input_mut().events.push(egui::Event::Text("Turn".into()));
    harness.run_steps(2);
    harness.get_by_role_and_label(egui::accesskit::Role::Button, "Add").click();
    harness.run_steps(3);
    assert!(harness.state().bookmark.is_none(), "the dialog closes");
    assert_eq!(harness.state().session.script.elements[3].bookmark.as_deref(), Some("Turn"));

    harness.state_mut().editor.pending_focus = Some((0, 0));
    harness.run_steps(3);
    open_go_to(&mut harness);
    harness.get_by_label("Bookmark").click();
    harness.run_steps(3);
    harness.get_by_label("Turn").click();
    harness.run_steps(3);
    assert!(harness.state().go_to.is_none(), "the dialog closes on success");
    assert_eq!(harness.state().session.caret.element, 3);
}

#[test]
fn hiding_the_outline_takes_its_paragraphs_off_the_page_and_out_of_the_arrows() {
    let (mut harness, _file) = harness("# Act One\n\nINT. HUT - DAY\n\n= She arrives.\n\nShe waits.\n");
    let shown = |harness: &Harness<'static, StorytellerApp>, n: usize| harness.state().editor.field_rect(n).is_some();
    assert!(shown(&harness, 0) && shown(&harness, 2), "both show at first");
    // The caret is in a synopsis when it hides: it moves on to the next paragraph drawn.
    harness.state_mut().editor.pending_focus = Some((2, 0));
    harness.run_steps(3);
    harness.state_mut().queued.push("view.outline".into());
    harness.run_steps(4);
    assert!(!shown(&harness, 0) && !shown(&harness, 2), "both are gone");
    assert_eq!(harness.state().session.script.elements.len(), 4, "from the page, not the script");
    assert_eq!(harness.state().session.caret.element, 3);
    assert!(!harness.state().prefs.get().view.outline, "the setting is kept");
    // Up from the action goes past the hidden synopsis, to the heading.
    press(&mut harness, egui::Key::ArrowUp, egui::Modifiers::NONE);
    harness.run_steps(3);
    assert_eq!(harness.state().session.caret.element, 1);
    // A jump that lands on a hidden one stops at the next drawn.
    harness.state_mut().editor.pending_focus = Some((0, 0));
    harness.run_steps(3);
    assert_eq!(harness.state().session.caret.element, 1);
    harness.state_mut().queued.push("view.outline".into());
    harness.run_steps(3);
    assert!(shown(&harness, 0) && shown(&harness, 2), "and they come back");
}

#[test]
fn the_autocomplete_lists_window_adds_removes_and_rebuilds() {
    let (mut harness, _file) = harness(RANGE_SCRIPT);
    harness.state_mut().queued.push("app.lists".into());
    harness.run_steps(3);
    assert!(harness.state().lists.is_some());
    if let Some(draft) = harness.state_mut().lists.as_mut() {
        draft.entry = "martha".into();
    }
    harness.get_by_role_and_label(egui::accesskit::Role::Button, "Add").click();
    harness.run_steps(3);
    assert_eq!(harness.state().session.script.lists.characters, ["MARTHA"]);
    assert!(harness.state().lists.as_ref().is_some_and(|d| d.entry.is_empty()), "ready for the next one");
    harness.get_by_label("Remove").click();
    harness.run_steps(3);
    assert!(harness.state().session.script.lists.characters.is_empty());
    harness.get_by_label("Rebuild from Script").click();
    harness.run_steps(3);
    assert_eq!(harness.state().session.script.lists.characters, ["NORA"]);
    // The setting for Tab reaches the session, and stays.
    harness.state_mut().queued.push("prefs.tab_extensions".into());
    harness.run_steps(2);
    assert!(harness.state().session.tab_opens_extensions && harness.state().prefs.get().general.tab_opens_extensions);
}

#[test]
fn paragraphs_far_off_screen_are_not_laid_out_but_keep_their_place() {
    let scene =
        "INT. HUT - DAY\n\nShe waits by the door for as long as the light lasts, and then a good while after that, counting.\n\nNORA\nIt held.\n\n";
    let (mut harness, _file) = harness(&scene.repeat(200));
    harness.state_mut().editor.pending_focus = Some((0, 0));
    harness.run_steps(4);
    let count = harness.state().session.script.elements.len();
    let last = count - 1;
    let widget =
        |harness: &Harness<'static, StorytellerApp>, n: usize| harness.state().automation.find(&format!("editor.element.{n}")).map(|w| w.rect);
    assert!(harness.state().editor.field_rect(last).is_none(), "the far end is not laid out");
    let far = widget(&harness, last).expect("but it is still listed");
    assert!(far.top() > 5000.0, "at its real place: {far:?}");

    // Heights stay right: what is skipped sits where laying it out would put it.
    let drawn_all = {
        let app = harness.state_mut();
        let edits = app.session.edits();
        app.editor.span = Some(super::editor::Span::between(
            storyteller_engine::Caret { element: 0, offset: 0 },
            storyteller_engine::Caret { element: 1, offset: 1 },
            edits,
        ));
        harness.run_steps(2);
        harness.state().editor.field_rect(last).expect("a selection lays out everything")
    };
    harness.state_mut().editor.span = None;
    harness.run_steps(2);
    assert!((drawn_all.top() - far.top()).abs() < 1.0, "{drawn_all:?} against {far:?}");

    // Going to a far paragraph draws it and gives it the keyboard.
    harness.state_mut().editor.pending_focus = Some((last, 0));
    harness.run_steps(4);
    assert!(harness.state().editor.field_rect(last).is_some());
    let id = egui::Id::unique(("storyteller.element", last));
    assert!(harness.ctx.memory(|m| m.has_focus(id)));
    assert!(harness.state().editor.field_rect(0).is_none(), "and the start is off screen now");

    // Text changed while off screen is measured again.
    let before = widget(&harness, last).expect("listed");
    harness.state_mut().session.script.elements[1].text = "Longer. ".repeat(60);
    harness.state_mut().session.invalidate_layout();
    harness.run_steps(4);
    let after = widget(&harness, last).expect("listed");
    assert!(after.top() != before.top() || harness.state().editor.field_rect(1).is_none());
}

#[test]
fn copy_scene_puts_the_scene_on_the_clipboard() {
    let (mut harness, _file) = harness("INT. HUT - DAY\n\nOne.\n\nEXT. RIDGE - DAWN\n\nNORA\nIt held.\n");
    harness.state_mut().editor.pending_focus = Some((3, 0));
    harness.run_steps(3);
    harness.state_mut().queued.push("edit.copy_scene".into());
    harness.step();
    let copied: Vec<String> = harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|c| if let egui::OutputCommand::CopyText(t) = c { Some(t.clone()) } else { None })
        .collect();
    assert_eq!(copied.len(), 1, "one copy");
    assert!(copied[0].starts_with("EXT. RIDGE - DAWN") && copied[0].contains("NORA\nIt held.") && !copied[0].contains("HUT"), "{copied:?}");
    harness.run_steps(2);
    assert_eq!(harness.state().status, "Copied the scene (3 elements)");
}

#[test]
fn go_to_by_typing_moves_the_highlight_and_the_page_tab_takes_the_keyboard() {
    let (mut harness, _file) = harness(SCRIPT);
    harness.state_mut().editor.pending_focus = Some((1, 0));
    harness.run_steps(3);
    assert_eq!(harness.state().current_scene(), 1);
    open_go_to(&mut harness);
    // The Page tab, clicked: the number field has the keyboard, so typing goes in.
    harness.get_by_label("Page").click();
    harness.run_steps(3);
    harness.get_by_label("Scene").click();
    harness.run_steps(3);
    harness.input_mut().events.push(egui::Event::Text("5".into()));
    harness.run_steps(2);
    assert_eq!(harness.state().go_to.as_ref().map(|d| d.text.clone()).as_deref(), Some("5"), "typing after a tab click reaches the field");
    harness.key_press(egui::Key::Enter);
    harness.run_steps(4);
    assert!(harness.state().go_to.is_none());
    let caret = harness.state().session.caret.element;
    assert_eq!(caret, 4, "scene 5's heading");
    assert_eq!(harness.state().current_scene(), 3, "the navigator highlights the scene gone to");
    assert_eq!(harness.state().editor.focused, Some(4), "and the editor has the keyboard there");
}

#[test]
fn cut_copy_paste_keys_are_listed_but_left_to_the_text_fields() {
    let (harness, _file) = harness(SCRIPT);
    let rows = harness.state().shortcut_rows(&harness.ctx);
    for label in ["Cut", "Copy", "Paste", "Select All"] {
        let row = rows.iter().find(|r| r.label == label).unwrap_or_else(|| panic!("Keyboard Shortcuts lists {label}"));
        assert!(!row.keys.is_empty(), "{label} shows its keys");
    }
    let bound: Vec<&str> = harness.state().shortcuts.iter().map(|(_, id)| *id).collect();
    for id in ["app.cut", "app.copy", "app.paste", "app.select_all"] {
        assert!(!bound.contains(&id), "{id} is not bound: the text fields keep its keys");
    }
}

#[test]
fn new_tv_script_asks_the_shape_and_remembers_it() {
    let (mut harness, _file) = harness(SCRIPT);
    harness.state_mut().queued.push("file.new_tv".into());
    harness.run_steps(3);
    assert_eq!(harness.state().new_tv, Some(storyteller_core::model::TvShape::OneHour), "one-hour first, the default");
    harness.get_by_label_contains("Half-hour").click();
    harness.run_steps(2);
    harness.get_by_label("Create").click();
    harness.run_steps(4);
    assert!(harness.state().new_tv.is_none(), "the dialog closes");
    let acts: Vec<String> =
        harness.state().session.script.elements.iter().filter(|e| e.kind == storyteller_core::ElementKind::NewAct).map(|e| e.text.clone()).collect();
    assert_eq!(acts, ["COLD OPEN", "ACT ONE", "ACT TWO", "ACT THREE", "TAG"]);
    assert_eq!(harness.state().session.caret.element, 1, "ready to write the cold open's first scene");
    assert_eq!(harness.state().prefs.get().general.tv_shape, storyteller_core::model::TvShape::HalfHour, "and the choice is remembered");
    // Next time it offers half-hour first.
    harness.state_mut().queued.push("file.new_tv".into());
    harness.run_steps(3);
    assert_eq!(harness.state().new_tv, Some(storyteller_core::model::TvShape::HalfHour));
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    assert!(harness.state().new_tv.is_none(), "Escape closes it");
}

#[test]
fn acts_head_their_scenes_in_the_navigator_and_go_to_finds_them() {
    let script = "> TEASER <\n\nINT. HUT - NIGHT\n\nRain.\n\n> END OF TEASER <\n\n> ACT ONE <\n\nEXT. RIDGE - DAWN\n\nWind.\n\n> END OF ACT ONE <\n\n> TAG <\n";
    let (mut harness, _file) = harness(script);
    harness.state_mut().prefs.update(|p| p.view.navigator = true);
    harness.run_steps(3);
    let rect = |harness: &Harness<'static, StorytellerApp>, id: &str| {
        harness.state().automation.find(id).map(|w| w.rect).unwrap_or_else(|| panic!("{id} is on screen"))
    };
    // Each act sits above its scenes; the TAG, with none yet, still shows at the end.
    assert!(rect(&harness, "navigator.act.0").bottom() <= rect(&harness, "navigator.scene.0").top());
    assert!(rect(&harness, "navigator.scene.0").bottom() <= rect(&harness, "navigator.act.1").top());
    assert!(rect(&harness, "navigator.act.1").bottom() <= rect(&harness, "navigator.scene.1").top());
    assert!(rect(&harness, "navigator.scene.1").bottom() <= rect(&harness, "navigator.act.2").top());
    let click = |harness: &mut Harness<'static, StorytellerApp>, id: &str| {
        let pos = rect(harness, id).center();
        let press = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        harness.input_mut().events.extend([egui::Event::PointerMoved(pos), press(true)]);
        harness.step();
        harness.input_mut().events.push(press(false));
        harness.run_steps(4);
        let s = &harness.state().session;
        s.script.elements[s.caret.element].text.clone()
    };
    assert_eq!(click(&mut harness, "navigator.act.1"), "Wind.", "an act click goes into its first scene's action");
    assert_eq!(click(&mut harness, "navigator.act.2"), "TAG", "an act with no scene: its own line");

    open_go_to(&mut harness);
    if let Some(draft) = harness.state_mut().go_to.as_mut() {
        draft.mode = super::GoToMode::Act;
        draft.text = "teaser".into();
    }
    harness.run_steps(2);
    harness.get_by_label("Go").click();
    harness.run_steps(3);
    assert!(harness.state().go_to.is_none(), "the dialog closes on success");
    let s = &harness.state().session;
    assert_eq!(s.script.elements[s.caret.element].text, "TEASER");
}

#[test]
fn typing_on_an_act_line_brings_its_end_of_act_line() {
    let (mut harness, _file) = harness("> ACT ONE <\n\nINT. HUT - DAY\n\nRain.\n");
    harness.state_mut().editor.pending_focus = Some((0, "ACT ONE".len()));
    harness.run_steps(3);
    harness.input_mut().events.push(egui::Event::Text(" B".into()));
    harness.run_steps(4);
    let texts: Vec<String> = harness.state().session.script.elements.iter().map(|e| e.text.clone()).collect();
    assert_eq!(texts, ["ACT ONE B", "INT. HUT - DAY", "Rain.", "END OF ACT ONE B"]);
    assert_eq!(harness.state().session.caret.element, 0, "the caret stays on the act line");
}

#[test]
fn new_tv_script_offers_a_multi_camera_half_hour() {
    let (mut harness, _file) = harness(SCRIPT);
    harness.state_mut().queued.push("file.new_tv".into());
    harness.run_steps(3);
    harness.get_by_label_contains("Multi-camera").click();
    harness.run_steps(2);
    harness.get_by_label("Create").click();
    harness.run_steps(4);
    let session = &harness.state().session;
    assert!(session.script.is_lettered(), "lettered scenes");
    assert_eq!(session.layout.dialogue.spacing, 2, "double-spaced dialogue");
    assert_eq!(harness.state().prefs.get().general.tv_shape, storyteller_core::model::TvShape::MultiCam);
}

#[test]
fn format_bold_styles_the_selection_and_keeps_it_selected() {
    let (mut harness, _file) = harness("INT. HUT - DAY\n\nShe runs home.\n");
    harness.state_mut().editor.pending_focus = Some((1, 0));
    harness.run_steps(3);
    // Select "runs" in the paragraph, as a drag would.
    harness.state_mut().editor.cursor = Some(super::editor::Cursor { index: 1, anchor: 4, head: 8 });
    harness.run_steps(2);
    harness.state_mut().queued.push("app.bold".into());
    harness.run_steps(4);
    assert_eq!(harness.state().session.script.elements[1].text, "She **runs** home.");
    let selected = harness.state().editor.cursor.map(|c| (c.index, c.ordered().0));
    assert_eq!(selected, Some((1, 6)), "the word stays selected, inside the markers");
    // With no selection, the word the caret is in.
    harness.state_mut().editor.cursor = Some(super::editor::Cursor::at(1, "She **runs** ho".len()));
    harness.run_steps(2);
    harness.state_mut().queued.push("app.underline".into());
    harness.run_steps(4);
    assert_eq!(harness.state().session.script.elements[1].text, "She **runs** _home_.");
}

#[test]
fn close_leaves_an_empty_script_and_open_recent_brings_it_back() {
    let (mut harness, file) = harness(SCRIPT);
    let path = file.path().display().to_string();
    harness.state_mut().recent.push(&path);
    harness.run_steps(2);
    let labels: Vec<String> = harness.state().menu_entries("File").into_iter().map(|e| e.label).collect();
    let open = labels.iter().position(|l| l == "Open…").unwrap();
    assert_eq!(labels.get(open + 1).map(String::as_str), Some("Open Recent"), "{labels:?}");
    assert!(labels.iter().any(|l| l == "Close"));

    harness.state_mut().queued.push("app.close".into());
    harness.run_steps(3);
    assert!(harness.state().session.path.is_none(), "the script is closed");
    assert!(harness.state().session.script.elements.iter().all(|e| e.text.is_empty()), "and an empty one is open");

    let recent = harness.state().recent_items();
    assert_eq!(recent.first().map(|(id, _)| id.as_str()), Some("app.open_recent.0"));
    let name = file.path().file_name().unwrap().to_string_lossy().into_owned();
    assert!(recent[0].1.starts_with(&name), "{:?} names the file", recent[0].1);
    harness.state_mut().queued.push("app.open_recent.0".into());
    harness.run_steps(3);
    assert_eq!(harness.state().session.path.as_deref(), Some(file.path()), "Open Recent opens it again");

    harness.state_mut().queued.push("app.clear_recent".into());
    harness.run_steps(2);
    assert!(harness.state().recent_items().is_empty());
    assert!(!harness.state().menu_entries("File").into_iter().find(|e| e.label == "Open Recent").unwrap().enabled, "an empty list is greyed out");
}

/// Answers the file window that is up: a file, or Cancel.
fn answer(harness: &mut Harness<'static, StorytellerApp>, path: Option<std::path::PathBuf>) {
    harness.state_mut().test_file_window.take().expect("a file window is up").send(path).expect("and waiting");
    harness.run_steps(3);
    assert!(harness.state().file_window.is_none(), "answered");
}

#[test]
fn nothing_changes_the_script_under_a_file_window() {
    let dir = tempfile::tempdir().unwrap();
    let (mut harness, file) = harness(SCRIPT);
    let before = harness.state().session.script.clone();
    harness.state_mut().queued.push("file.save_as".into());
    harness.run_steps(3);
    assert!(harness.state().file_window.is_some(), "the app goes on drawing while the window is up");
    for id in ["file.new", "file.open", "edit.undo", "app.open_recent.0", "file.export_text"] {
        harness.state_mut().queued.push(id.into());
        harness.run_steps(2);
    }
    let state = harness.state();
    assert!(state.file_window.is_some() && state.prompt.is_none() && state.session.path.as_deref() == Some(file.path()));
    answer(&mut harness, None);
    assert_eq!(harness.state().session.script, before);
    assert_eq!(harness.state().session.path.as_deref(), Some(file.path()), "cancelled: saved nowhere else");

    let to = dir.path().join("Pilot.mstory");
    harness.state_mut().queued.push("file.save_as".into());
    harness.run_steps(3);
    answer(&mut harness, Some(to.clone()));
    assert!(to.exists() && harness.state().session.path.as_deref() == Some(to.as_path()));

    harness.state_mut().queued.push("file.export_text".into());
    harness.run_steps(3);
    answer(&mut harness, Some(dir.path().join("Pilot.txt")));
    assert!(dir.path().join("Pilot.txt").exists());

    // A window that goes away without an answer is cancelled.
    harness.state_mut().queued.push("file.open".into());
    harness.run_steps(3);
    harness.state_mut().test_file_window = None;
    harness.run_steps(3);
    assert!(harness.state().file_window.is_none());
    harness.state_mut().queued.push("file.open".into());
    harness.run_steps(3);
    answer(&mut harness, Some(file.path().to_path_buf()));
    assert_eq!(harness.state().session.path.as_deref(), Some(file.path()));
}

#[test]
fn saving_from_the_unsaved_question_waits_for_the_file_window() {
    let dir = tempfile::tempdir().unwrap();
    let to = dir.path().join("Pilot.mstory");
    let (mut harness, _file) = harness(SCRIPT);
    harness.state_mut().session.dirty = true;
    harness.state_mut().session.path = None;
    harness.state_mut().queued.push("file.new".into());
    harness.run_steps(4);
    for path in [None, Some(to.clone())] {
        harness.get_by_label("Save").click();
        harness.run_steps(4);
        answer(&mut harness, path.clone());
        assert_eq!(harness.state().prompt.is_none(), path.is_some(), "Cancel asks again; a file saves and goes on");
        assert_eq!(harness.state().session.script.elements.len() > 2, path.is_none(), "and only then is the script put away");
    }
    assert!(to.exists());
}

#[test]
fn dont_save_throws_nothing_away_until_the_script_is_gone() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("Missing.mstory");
    let damaged = dir.path().join("Damaged.mstory");
    std::fs::write(&damaged, "not a script").unwrap();
    let another = dir.path().join("Another.fountain");
    std::fs::write(&another, "INT. ANOTHER - DAY\n\nElsewhere.\n").unwrap();
    let copies = || crate::recovery::waiting(dir.path()).iter().map(|p| crate::recovery::name_of(p)).collect::<Vec<_>>();
    let line = "INT. NEVER SAVED - DAY";
    let (mut harness, _file) = harness("INT. A - DAY\n\nOne.\n");
    {
        let state = harness.state_mut();
        state.run("file.new", Default::default());
        state.recovery_dir = Some(dir.path().to_path_buf());
        state.recovery_name = state.fresh_recovery_name();
        state.run("element.set_text", super::params(&[("index", serde_json::json!(0)), ("text", serde_json::json!(line))]));
        state.keep_recovery_copy();
    }
    let dont_save = |harness: &mut Harness<'static, StorytellerApp>| {
        harness.run_steps(4);
        harness.get_by_label("Don't Save").click();
        harness.run_steps(4);
    };
    let still_here = |harness: &Harness<'static, StorytellerApp>, what: &str| {
        let state = harness.state();
        assert_eq!((state.session.dirty, state.session.script.elements[0].text.as_str()), (true, line), "{what}: the script is here, unsaved");
        assert_eq!(copies(), ["Untitled"], "{what}: and so is its recovery copy");
        assert_eq!(state.recovery_name, "Untitled", "{what}: under its own name");
    };

    // Open, then Cancel; and Open, then a file that won't.
    for (what, chosen) in [("cancelled", None), ("missing", Some(missing.clone())), ("damaged", Some(damaged.clone()))] {
        harness.state_mut().queued.push("file.open".into());
        dont_save(&mut harness);
        still_here(&harness, "file window up");
        answer(&mut harness, chosen);
        still_here(&harness, what);
    }
    // Open Recent, or the Finder, with one that won't open.
    for path in [missing, damaged] {
        let ctx = harness.ctx.clone();
        harness.state_mut().guard_unsaved(&ctx, super::Pending::Open(Some(path)));
        dont_save(&mut harness);
        still_here(&harness, "open recent");
    }
    // Quitting, when the app doesn't end: it asks again.
    let ctx = harness.ctx.clone();
    harness.state_mut().guard_unsaved(&ctx, super::Pending::Close);
    dont_save(&mut harness);
    still_here(&harness, "quit");
    assert!(harness.state().quit_agreed());
    harness.state_mut().discard_confirmed = std::time::Instant::now().checked_sub(super::QUIT_WITHIN);
    assert!(!harness.state().quit_agreed(), "a quit that did not happen is no longer agreed to");
    harness.state_mut().forget_if_discarded();
    still_here(&harness, "quit later");

    // When the script really goes, so does its copy: to another script, a new one, the app.
    harness.state_mut().queued.push("file.open".into());
    dont_save(&mut harness);
    answer(&mut harness, Some(another));
    assert!(copies().is_empty() && !harness.state().session.dirty && harness.state().error.is_none());
    for action in [super::Pending::New, super::Pending::Sample, super::Pending::NewTv(Default::default()), super::Pending::Close] {
        let quits = matches!(action, super::Pending::Close);
        let state = harness.state_mut();
        state.session.dirty = true;
        state.keep_recovery_copy();
        assert_eq!(copies().len(), 1);
        let ctx = harness.ctx.clone();
        harness.state_mut().guard_unsaved(&ctx, action);
        dont_save(&mut harness);
        if quits {
            assert_eq!(copies().len(), 1, "until the app ends");
            harness.state_mut().forget_if_discarded();
        }
        assert!(copies().is_empty());
    }
}

#[test]
fn a_save_asks_before_dropping_set_aside_text() {
    let dir = tempfile::tempdir().unwrap();
    let recovery = dir.path().join("Recovery");
    let package = dir.path().join("Pilot.mstory");
    let (mut harness, _file) = harness("INT. A - DAY\n\n/* Kept for later. */\n\nOne.\n");
    let elements = harness.state().session.script.elements.len();
    harness.state_mut().recovery_dir = Some(recovery.clone());

    // Save As: Return, Escape and Cancel write nothing and change nothing.
    for answer in ["return", "escape", "cancel"] {
        let state = harness.state_mut();
        state.session.dirty = true;
        state.queued.push("file.save_as".into());
        harness.run_steps(3);
        harness.state_mut().test_file_window.take().unwrap().send(Some(package.clone())).unwrap();
        harness.run_steps(3);
        assert!(harness.state().set_aside.is_some(), "{answer}: asked");
        match answer {
            "return" => harness.key_press(egui::Key::Enter),
            "escape" => harness.key_press(egui::Key::Escape),
            _ => harness.get_by_label("Cancel").click(),
        }
        harness.run_steps(3);
        let state = harness.state();
        assert!(state.set_aside.is_none() && state.session.dirty && !package.exists(), "{answer}");
        assert!(state.session.path.as_ref().is_some_and(|p| p.extension().is_some_and(|e| e == "fountain")), "{answer}: still the Fountain script");
        assert_eq!(state.session.script.elements.len(), elements, "{answer}: the key did not reach the script");
    }
    let copy = crate::recovery::waiting(&recovery);
    assert!(std::fs::read_to_string(&copy[0]).unwrap().contains("/* Kept for later. */"), "and the recovery copy has it");

    // A first save that replaces a file, on the way to New: each question waits for the next.
    std::fs::write(&package, "another script").unwrap();
    harness.state_mut().session.path = Some(dir.path().join("Pilot"));
    harness.state_mut().queued.push("file.new".into());
    harness.run_steps(4);
    harness.get_by_label("Save").click();
    harness.run_steps(4);
    harness.get_by_label("Replace").click();
    harness.run_steps(4);
    assert!(harness.state().set_aside.is_some() && harness.state().prompt.is_some());
    assert_eq!(std::fs::read_to_string(&package).unwrap(), "another script");
    harness.get_by_label("Cancel").click();
    harness.run_steps(4);
    assert!(harness.state().prompt.is_some() && harness.state().session.dirty, "back to the question about unsaved changes");
    harness.get_by_label("Cancel").click();
    harness.run_steps(4);

    // Save Without It saves, and the same save again does not ask; more set aside does.
    harness.state_mut().session.path = Some(package.clone());
    harness.state_mut().save(false);
    harness.run_steps(3);
    harness.get_by_label("Save Without It").click();
    harness.run_steps(3);
    assert!(!harness.state().session.dirty && storyteller_engine::files::open(&package).is_ok());
    let state = harness.state_mut();
    state.session.dirty = true;
    assert!(state.save(false) && state.set_aside.is_none());
    state.session.script.boneyard_end.push("/* More. */".into());
    state.session.dirty = true;
    assert!(!state.save(false) && state.set_aside.is_some() && state.session.dirty);
    state.set_aside = None;

    // On the way out: Save Without It carries on.
    state.queued.push("file.new".into());
    harness.run_steps(4);
    harness.get_by_label("Save").click();
    harness.run_steps(4);
    harness.get_by_label("Save Without It").click();
    harness.run_steps(4);
    let state = harness.state();
    assert!(state.prompt.is_none() && state.set_aside.is_none() && state.session.path.is_none(), "and the new script is open");
}

/// Tabs to the button with this label, then presses `key` on it.
fn press_button(harness: &mut Harness<'static, StorytellerApp>, label: &str, key: egui::Key) {
    for _ in 0..12 {
        if harness.get_by_label(label).is_focused() {
            break;
        }
        harness.key_press(egui::Key::Tab);
        harness.run_steps(2);
    }
    assert!(harness.get_by_label(label).is_focused(), "Tab reaches {label}");
    harness.key_press(key);
    harness.run_steps(4);
}

/// A script with set-aside text to save at `path`, and "Save changes?" on screen.
fn asked_to_save_set_aside(path: &std::path::Path) -> (Harness<'static, StorytellerApp>, tempfile::NamedTempFile) {
    let (mut harness, file) = harness("INT. A - DAY\n\n/* Kept for later. */\n\nOne.\n");
    harness.state_mut().session.dirty = true;
    harness.state_mut().session.path = Some(path.to_path_buf());
    harness.state_mut().queued.push("file.new".into());
    harness.run_steps(4);
    (harness, file)
}

#[test]
fn the_key_that_presses_save_does_not_answer_the_set_aside_question() {
    for key in [egui::Key::Enter, egui::Key::Space] {
        let dir = tempfile::tempdir().unwrap();
        let (mut harness, _file) = asked_to_save_set_aside(&dir.path().join("Pilot.mstory"));
        press_button(&mut harness, "Save", key);
        assert!(harness.state().set_aside.is_some(), "{key:?}");
    }
}

#[test]
fn the_key_that_presses_replace_does_not_answer_the_set_aside_question() {
    for key in [egui::Key::Enter, egui::Key::Space] {
        let dir = tempfile::tempdir().unwrap();
        let there = dir.path().join("Pilot.mstory");
        std::fs::write(&there, "another script").unwrap();
        let (mut harness, _file) = asked_to_save_set_aside(&dir.path().join("Pilot"));
        harness.get_by_label("Save").click();
        harness.run_steps(4);
        press_button(&mut harness, "Replace", key);
        assert!(harness.state().set_aside.is_some(), "{key:?}");
        assert_eq!(std::fs::read_to_string(&there).unwrap(), "another script");
    }
}

#[test]
fn keys_press_the_focused_button_of_the_set_aside_question() {
    use egui::Key;
    for (button, key, saves) in [
        ("Save Without It", Key::Enter, true),
        ("Save Without It", Key::Space, true),
        ("Save Without It", Key::Escape, false),
        ("Cancel", Key::Enter, false),
        ("Cancel", Key::Space, false),
        ("Cancel", Key::Escape, false),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let package = dir.path().join("Pilot.mstory");
        let (mut harness, _file) = asked_to_save_set_aside(&package);
        harness.get_by_label("Save").click();
        harness.run_steps(4);
        assert!(harness.get_by_label("Cancel").is_focused(), "Cancel is the default");
        press_button(&mut harness, button, key);
        let state = harness.state();
        assert!(state.set_aside.is_none(), "{key:?} on {button}");
        assert_eq!((package.exists(), state.prompt.is_none(), state.session.path.is_none()), (saves, saves, saves), "{key:?} on {button}");
    }
}

#[test]
fn a_key_held_down_does_not_answer_the_set_aside_question() {
    for key in [egui::Key::Enter, egui::Key::Space] {
        let dir = tempfile::tempdir().unwrap();
        let (mut harness, _file) = asked_to_save_set_aside(&dir.path().join("Pilot.mstory"));
        while !harness.get_by_label("Save").is_focused() {
            harness.key_press(egui::Key::Tab);
            harness.run_steps(2);
        }
        for _ in 0..6 {
            harness.input_mut().events.push(egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
            harness.run_steps(2);
        }
        assert!(harness.state().set_aside.is_some(), "{key:?} held down");
    }
}

#[test]
fn return_on_cancel_makes_no_new_tv_script() {
    let (mut harness, _file) = harness(SCRIPT);
    harness.state_mut().queued.push("file.new_tv".into());
    harness.run_steps(4);
    harness.get_by_label("Cancel").focus();
    harness.run_steps(2);
    press_button(&mut harness, "Cancel", egui::Key::Enter);
    let state = harness.state();
    assert!(state.new_tv.is_none() && state.session.path.is_some(), "the script is still open");
}

#[test]
fn new_tv_script_holds_the_keyboard() {
    use egui::Key;
    for across in [false, true] {
        let (mut harness, _file) = harness(SCRIPT);
        harness.state_mut().editor.pending_focus = Some((1, 4));
        harness.run_steps(3);
        if across {
            pointer_free_span(&mut harness, (1, 0), (3, 2));
        }
        let before = harness.state().session.script.clone();
        harness.state_mut().queued.push("file.new_tv".into());
        // One frame for the command, one to draw the question.
        harness.run_steps(2);
        for key in [Key::Tab, Key::Backspace, Key::Delete, Key::Tab, Key::Tab, Key::Tab, Key::Tab, Key::Tab, Key::Tab] {
            harness.key_press(key);
            harness.input_mut().events.push(egui::Event::Text("x".into()));
            harness.run_steps(1);
            assert!(harness.state().session.script == before, "{key:?} left the script alone");
        }
        // Tab goes round the question, and Space answers it there.
        press_button(&mut harness, "Cancel", Key::Space);
        assert!(harness.state().new_tv.is_none() && harness.state().session.script == before);
    }
}

#[test]
fn typing_reaches_the_script_after_a_question() {
    use egui::Key;
    let set_aside = "INT. A - DAY\n\n/* Kept. */One.\n\nTwo.\n";
    let asked = |question: &str, dir: &std::path::Path| {
        let (mut harness, file) = harness(set_aside);
        harness.state_mut().editor.pending_focus = Some((1, 4));
        harness.run_steps(3);
        let state = harness.state_mut();
        state.session.dirty = true;
        match question {
            "unsaved" => state.queued.push("file.new".into()),
            "new tv" => state.queued.push("file.new_tv".into()),
            "title page" => state.queued.push("app.title_page".into()),
            "set aside" => state.set_aside = Some(dir.join("Pilot.mstory")),
            "replace" => state.replace = Some(dir.join("Pilot.mstory")),
            _ => state.recovered = Some(dir.join("Pilot.fountain")),
        }
        harness.run_steps(4);
        (harness, file)
    };
    let mut wrong = Vec::new();
    for (question, button, key, element, text) in [
        ("unsaved", "Cancel", None, 1, "One.z"),
        ("unsaved", "Cancel", Some(Key::Space), 1, "One.z"),
        ("unsaved", "Cancel", Some(Key::Enter), 1, "One.z"),
        ("unsaved", "Don't Save", None, 0, "Z"),
        ("unsaved", "Don't Save", Some(Key::Enter), 0, "Z"),
        ("unsaved", "Save", None, 0, "Z"),
        ("new tv", "Cancel", None, 1, "One.z"),
        ("new tv", "Cancel", Some(Key::Enter), 1, "One.z"),
        ("new tv", "Cancel", Some(Key::Escape), 1, "One.z"),
        ("title page", "Cancel", None, 1, "One.z"),
        ("title page", "OK", None, 1, "One.z"),
        ("set aside", "Cancel", None, 1, "One.z"),
        ("set aside", "Cancel", Some(Key::Escape), 1, "One.z"),
        ("set aside", "Cancel", Some(Key::Enter), 1, "One.z"),
        ("set aside", "Save Without It", None, 1, "One.z"),
        ("replace", "Cancel", None, 1, "One.z"),
        ("replace", "Cancel", Some(Key::Escape), 1, "One.z"),
        ("recovery", "Later", None, 1, "One.z"),
        ("recovery", "Throw It Away", Some(Key::Enter), 1, "One.z"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let (mut harness, _file) = asked(question, dir.path());
        match key {
            None => harness.get_by_label(button).click(),
            Some(key) => press_button(&mut harness, button, key),
        }
        harness.run_steps(4);
        harness.input_mut().events.push(egui::Event::Text("z".into()));
        harness.run_steps(2);
        let elements = &harness.state().session.script.elements;
        let found = elements.get(element).map(|e| e.text.clone()).unwrap_or_default();
        if found != text {
            wrong.push(format!("{question}, {button}, {key:?}: {found}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    // One question leading to another: the script waits for the last.
    let dir = tempfile::tempdir().unwrap();
    let (mut harness, _file) = asked("new tv", dir.path());
    harness.get_by_label("Create").click();
    harness.run_steps(4);
    assert!(harness.state().prompt.is_some());
    harness.input_mut().events.push(egui::Event::Text("z".into()));
    harness.run_steps(2);
    assert_eq!(harness.state().session.script.elements[1].text, "One.");
    harness.get_by_label("Don't Save").click();
    harness.run_steps(4);
    harness.input_mut().events.push(egui::Event::Text("z".into()));
    harness.run_steps(2);
    assert_eq!(harness.state().session.script.elements[1].text, "Z", "in the first scene's heading");
}

#[test]
fn a_crash_under_a_file_window_leaves_a_recovery_copy() {
    let dir = tempfile::tempdir().unwrap();
    for (n, saved) in [false, true].into_iter().enumerate() {
        let recovery = dir.path().join(n.to_string());
        let line = "Typed a moment ago.";
        {
            let (mut harness, _file) = harness(SCRIPT);
            let state = harness.state_mut();
            state.recovery_dir = Some(recovery.clone());
            if !saved {
                state.session.path = None;
            }
            state.recovery_name = state.fresh_recovery_name();
            // Just copied, so the copy made every minute is not due.
            state.last_autosave = std::time::Instant::now();
            state.run("element.set_text", super::params(&[("index", serde_json::json!(1)), ("text", serde_json::json!(line))]));
            assert!(state.session.dirty);
            assert!(crate::recovery::waiting(&recovery).is_empty());
            state.queued.push("file.save_as".into());
            harness.run_steps(3);
            assert!(harness.state().file_window.is_some());
            // Dropped here, unanswered, as a crash would leave it.
        }
        let (mut harness, _file) = harness("INT. ANOTHER - DAY\n");
        harness.state_mut().recovery_dir = Some(recovery);
        assert!(harness.state_mut().find_recovery(), "the next launch offers it");
        harness.run_steps(2);
        harness.get_by_label("Open the Copy").click();
        harness.run_steps(3);
        let state = harness.state();
        assert!(state.session.dirty && state.session.script.elements.iter().any(|e| e.text == line), "saved before: {saved}");
    }
}

#[test]
fn a_save_replaces_another_file_only_when_told_to() {
    let dir = tempfile::tempdir().unwrap();
    let (typed, whole) = (dir.path().join("Pilot"), dir.path().join("Pilot.mstory"));
    let theirs = || std::fs::read(&whole).unwrap() == b"another script";
    let (mut harness, _file) = harness(SCRIPT);

    // Nothing there: the ending is added, with no question.
    harness.state_mut().session.path = Some(typed.clone());
    assert!(harness.state_mut().save(false) && whole.exists());

    // Something there: Cancel and Escape leave it alone, and the script unsaved.
    std::fs::write(&whole, "another script").unwrap();
    for escape in [false, true] {
        let state = harness.state_mut();
        state.session.dirty = true;
        state.session.path = Some(typed.clone());
        assert!(!state.save(false));
        harness.run_steps(3);
        if escape {
            harness.key_press(egui::Key::Escape);
        } else {
            harness.get_by_label("Cancel").click();
        }
        harness.run_steps(3);
        assert!(harness.state().replace.is_none() && harness.state().session.dirty && theirs());
    }

    // Neither the Enter key nor time answers it; opening another script drops it.
    assert!(!harness.state_mut().save(false));
    harness.run_steps(3);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert!(harness.state().replace.is_some() && theirs());
    harness.state_mut().after_open();
    assert!(harness.state().replace.is_none() && theirs());

    // From the question about unsaved changes: that one waits, and Replace carries it out.
    harness.state_mut().session.dirty = true;
    harness.state_mut().session.path = Some(typed);
    harness.state_mut().queued.push("file.new".into());
    harness.run_steps(4);
    harness.get_by_label("Save").click();
    harness.run_steps(4);
    assert!(harness.state().replace.is_some() && harness.state().prompt.is_some() && theirs());
    harness.get_by_label("Replace").click();
    harness.run_steps(4);
    let state = harness.state();
    assert!(state.replace.is_none() && state.prompt.is_none() && !theirs());
    assert!(state.session.path.is_none(), "and the new script is open");
}

#[test]
fn a_recovery_copy_is_offered_and_opens_as_unsaved_work() {
    let (mut harness, _file) = harness(SCRIPT);
    let dir = tempfile::tempdir().unwrap();
    let names = |dir: &std::path::Path| crate::recovery::waiting(dir).iter().map(|p| crate::recovery::name_of(p)).collect::<Vec<_>>();
    crate::recovery::write(dir.path(), "Pilot", b"INT. LOST - NIGHT\n\nThe unsaved line.\n").unwrap();
    harness.state_mut().recovery_dir = Some(dir.path().to_path_buf());
    assert!(harness.state_mut().find_recovery());
    harness.run_steps(2);
    harness.get_by_label("Open the Copy").click();
    harness.run_steps(3);
    let state = harness.state();
    assert!(state.recovered.is_none(), "answered");
    assert!(state.session.dirty && state.session.path.is_none(), "unsaved work, to be saved somewhere");
    assert!(state.session.script.elements.iter().any(|e| e.text == "The unsaved line."));
    assert_eq!(names(dir.path()), ["Pilot"], "the copy stays until the work is saved or thrown away");
    assert_eq!(state.recovery_name, "Pilot", "and this script's copies go on under its name");

    // Don't Save throws the recovered work's copy away, and nothing else.
    crate::recovery::write(dir.path(), "Untitled", b"INT. WAITING - DAY\n").unwrap();
    harness.state_mut().queued.push("file.new".into());
    harness.run_steps(4);
    harness.get_by_label("Don't Save").click();
    harness.run_steps(4);
    assert_eq!(names(dir.path()), ["Untitled"], "the other waiting copy is untouched");
    assert_eq!(harness.state().recovery_name, "Untitled 2", "a new script never writes over a waiting copy");

    // Later leaves the copy, and the open script's own copies cannot take its name.
    assert!(harness.state_mut().find_recovery());
    harness.run_steps(2);
    harness.get_by_label("Later").click();
    harness.run_steps(2);
    assert!(harness.state().recovered.is_none());
    harness.state_mut().queued.push("file.new".into());
    harness.run_steps(3);
    assert_ne!(harness.state().recovery_name, "Untitled");
    assert_eq!(names(dir.path()), ["Untitled"], "still there for the next launch");

    // Throw It Away.
    assert!(harness.state_mut().find_recovery());
    harness.run_steps(2);
    harness.get_by_label("Throw It Away").click();
    harness.run_steps(2);
    assert!(crate::recovery::waiting(dir.path()).is_empty());
}

#[test]
fn the_spelling_menu_switches_between_us_and_uk_english() {
    let (mut harness, _file) = harness("INT. HUT - DAY\n\nThe colour fades.\n");
    harness.run_steps(2);
    assert_eq!(harness.state().prefs.get().general.spelling_language, "en_US", "in memory, US English whatever the machine");
    assert!(harness.state().editor.misspelled.get(&1).is_some_and(|w| !w.is_empty()), "colour is marked in US English");
    harness.state_mut().queued.push("prefs.spelling_uk".into());
    harness.run_steps(3);
    assert_eq!(harness.state().checked("prefs.spelling_uk"), Some(true));
    assert!(harness.state().editor.misspelled.get(&1).is_none_or(|w| w.is_empty()), "and right in UK English");
}

#[test]
fn scene_properties_title_and_colour_the_navigator_row() {
    let (mut harness, _file) = harness("INT. HUT - DAY\n\nRain.\n\nEXT. RIDGE - DAWN\n\nWind.\n");
    harness.state_mut().prefs.update(|p| p.view.navigator = true);
    harness.run_steps(3);
    harness.state_mut().open_scene_dialog(2);
    harness.run_steps(3);
    harness.get_by_label("Title").focus();
    if let Some(draft) = harness.state_mut().scene_dialog.as_mut() {
        draft.title = "The climb".into();
        draft.summary = "Nora climbs.".into();
    }
    let blue = harness.state().automation.find("dialog.scene.color.blue").map(|w| w.rect.center()).unwrap();
    let press = |pressed| egui::Event::PointerButton { pos: blue, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    harness.input_mut().events.extend([egui::Event::PointerMoved(blue), press(true)]);
    harness.step();
    harness.input_mut().events.push(press(false));
    harness.run_steps(2);
    harness.get_by_label("OK").click();
    harness.run_steps(3);
    assert!(harness.state().scene_dialog.is_none());
    let meta = &harness.state().session.script.elements[2].scene;
    assert_eq!((meta.title.as_str(), meta.summary.as_str(), meta.color.as_deref()), ("The climb", "Nora climbs.", Some("#6FA8DC")));
    let row = harness.state().automation.find("navigator.scene.1").map(|w| w.label.clone());
    assert_eq!(row.as_deref(), Some("The climb"), "the title stands in for the heading");
}

#[test]
fn the_character_table_opens_and_a_name_goes_to_the_first_line() {
    let (mut harness, _file) = harness("INT. HUT - DAY\n\nRain.\n\nNORA\nIt held.\n\nOWEN\nDid it?\n");
    harness.state_mut().queued.push("app.characters".into());
    harness.run_steps(3);
    assert!(harness.state().characters);
    harness.get_by_label("OWEN").click();
    harness.run_steps(4);
    assert_eq!(harness.state().session.caret.element, 4, "OWEN's cue");
}

#[test]
fn the_reports_window_shows_each_report() {
    let (mut harness, _file) = harness("INT. HUT - DAY\n\nNORA\nIt held.\n\nEXT. RIDGE - DAWN\n\nOWEN\nGo.\n");
    harness.state_mut().queued.push("app.reports".into());
    harness.run_steps(3);
    assert_eq!(harness.state().reports, Some("scenes"));
    assert!(harness.query_by_label("RIDGE").is_some(), "a scene's location in the table");
    assert!(harness.query_by_label("Export PDF…").is_some());
    harness.get_by_label("Locations").click();
    harness.run_steps(3);
    assert_eq!(harness.state().reports, Some("locations"));
    assert!(harness.query_by_label("2 locations").is_some(), "the totals line");
    harness.get_by_label("Cast").click();
    harness.run_steps(3);
    assert_eq!(harness.state().reports, Some("cast"));
    assert!(harness.query_by_label("OWEN").is_some());
}

#[test]
fn number_scenes_asks_how_and_numbers() {
    let (mut harness, _file) = harness("INT. A - DAY #5#\n\nINT. NEW - DAY\n\nINT. B - DAY #6#\n");
    harness.state_mut().queued.push("scene.number".into());
    harness.run_steps(3);
    assert!(harness.state().numbering.as_ref().is_some_and(|d| d.keep_existing), "keeps existing numbers when there are some");
    harness.get_by_label("Number").click();
    harness.run_steps(3);
    assert!(harness.state().numbering.is_none());
    assert_eq!(harness.state().session.script.elements[1].scene_number.as_deref(), Some("5A"));
    harness.state_mut().session.caret = storyteller_engine::Caret { element: 1, offset: 0 };
    harness.state_mut().queued.push("app.edit_scene_number".into());
    harness.run_steps(3);
    if let Some(draft) = harness.state_mut().scene_number.as_mut() {
        draft.number = "6".into();
    }
    harness.get_by_label("OK").click();
    harness.run_steps(3);
    let error = harness.state().scene_number.as_ref().and_then(|d| d.error.clone()).unwrap_or_default();
    assert!(error.contains("already has the number 6"), "{error}");
}

#[test]
fn the_revisions_window_adds_the_next_set() {
    let (mut harness, _file) = harness(SCRIPT);
    harness.state_mut().queued.push("app.revisions".into());
    harness.run_steps(3);
    harness.get_by_label("Add White Revision").click();
    harness.run_steps(3);
    harness.get_by_label("Add Blue Revision").click();
    harness.run_steps(3);
    let sets = &harness.state().session.script.revisions.sets;
    assert_eq!(sets.iter().map(|s| s.name.split(' ').next().unwrap_or_default().to_string()).collect::<Vec<_>>(), ["White", "Blue"]);
    assert_eq!(harness.state().session.script.revisions.active, sets.last().map(|s| s.id));
}

#[test]
fn revision_mode_is_a_menu_toggle_and_mark_revised_marks_the_paragraph() {
    let (mut harness, _file) = harness(SCRIPT);
    harness.state_mut().queued.push("revisions.mode".into());
    harness.run_steps(3);
    assert_eq!(harness.state().checked("revisions.mode"), Some(true));
    harness.state_mut().editor.pending_focus = Some((1, 0));
    harness.run_steps(3);
    harness.state_mut().queued.push("app.mark_revised".into());
    harness.run_steps(3);
    assert!(!harness.state().session.script.elements[1].revised.is_empty(), "the paragraph is marked");
    harness.state_mut().queued.push("app.clear_revised".into());
    harness.run_steps(3);
    assert!(harness.state().session.script.elements[1].revised.is_empty());
}

#[test]
fn lock_pages_asks_first_and_offers_revision_mode() {
    let (mut harness, _file) = harness(SCRIPT);
    harness.state_mut().queued.push("pages.lock".into());
    harness.run_steps(3);
    assert!(!harness.state().session.script.pages_locked(), "nothing happens before the answer");
    harness.get_by_label("Turn on revision mode too").click();
    harness.run_steps(2);
    harness.get_by_label("Lock").click();
    harness.run_steps(3);
    let script = &harness.state().session.script;
    assert!(script.pages_locked());
    assert!(!script.revisions.mode, "the box was cleared");
    harness.state_mut().queued.push("pages.unlock_all".into());
    harness.run_steps(3);
    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    assert!(harness.state().session.script.pages_locked(), "Cancel keeps the locks");
    harness.state_mut().queued.push("pages.unlock_all".into());
    harness.run_steps(3);
    harness.get_by_label("Unlock").click();
    harness.run_steps(3);
    assert!(!harness.state().session.script.pages_locked());
}

#[test]
fn typing_keeps_the_pages_until_a_pause_and_headings_follow_at_once() {
    let script = format!("INT. HUT - DAY\n\n{}EXT. YARD - NIGHT\n\nRain.\n", "Short line.\n\n".repeat(20));
    let (mut harness, _file) = harness(&script);
    harness.state_mut().prefs.update(|p| p.view.navigator = true);
    harness.state_mut().editor.pending_focus = Some((1, 0));
    harness.run_steps(4);
    let status = |harness: &Harness<'static, StorytellerApp>| harness.state().automation.find("status.page").map(|w| w.label.clone());
    assert_eq!(status(&harness).as_deref(), Some("Page 1 of 1"));

    // A long run of typing (one step is a quarter of a second here) fills a page and more.
    harness.event(egui::Event::Text("A long while passes and nothing moves. ".repeat(80)));
    harness.step();
    harness.step();
    assert!(harness.state().session.script.elements[1].text.len() > 3000, "the text went in");
    assert_eq!(status(&harness).as_deref(), Some("Page 1 of 1"), "the pages wait for a pause");
    harness.run_steps(2);
    assert_ne!(status(&harness).as_deref(), Some("Page 1 of 1"), "and catch up after it");

    // A heading being typed shows in the navigator at once.
    harness.state_mut().editor.pending_focus = Some((0, 14));
    harness.run_steps(4);
    harness.event(egui::Event::Text(" 2".into()));
    harness.step();
    harness.step();
    let row = harness.state().automation.find("navigator.scene.0").map(|w| w.label.clone());
    assert_eq!(row.as_deref(), Some("INT. HUT - DAY 2"));
}

/// Every command in the menus has something to run it: an arm of `run_command`, or a command
/// in the engine's registry, where anything without an arm goes. Ids are plain strings, so a
/// typo in either list would otherwise fail only when someone chose the menu item.
#[test]
fn every_menu_command_has_something_to_run_it() {
    let source = include_str!("app.rs");
    let start = source.find("fn run_command(").expect("run_command");
    let body = &source[start..];
    let body = &body[..body.find("\n    }\n").expect("the end of run_command")];
    let mut arms = std::collections::BTreeSet::new();
    for line in body.lines().map(str::trim_start).filter(|l| l.starts_with('"') && l.contains(" =>")) {
        let head = line.split(" =>").next().unwrap_or_default();
        arms.extend(head.split('|').map(|id| id.trim().trim_matches('"').to_string()));
    }
    assert!(arms.len() > 40, "read the arms of run_command: {}", arms.len());
    let registry = storyteller_engine::Registry::new();
    for command in &super::APP_COMMANDS {
        assert!(arms.contains(command.id) || registry.get(command.id).is_some(), "{} ({}) has nothing to run it", command.id, command.menu);
    }
    // Run from outside the fixed menus: File > Open Recent's Clear Menu (that menu is built
    // while the app runs) and the update notice's Restart to Update button.
    let built_at_run_time = ["app.clear_recent", "help.restart_to_update"];
    for id in &arms {
        assert!(
            super::APP_COMMANDS.iter().any(|c| c.id == id) || registry.get(id).is_some() || built_at_run_time.contains(&id.as_str()),
            "run_command has an arm for {id}, which no menu item or engine command names"
        );
    }
}

#[test]
fn typing_with_the_markup_hidden_keeps_it_right() {
    let (mut harness, _file) = harness("INT. HUT - DAY\n\nShe **runs** home.\n");
    // After "runs": inside its markers, so what is typed is bold too.
    harness.state_mut().editor.pending_focus = Some((1, "She **runs".len()));
    harness.run_steps(3);
    harness.input_mut().events.push(egui::Event::Text("s*".into()));
    harness.run_steps(3);
    assert_eq!(harness.state().session.script.elements[1].text, "She **runss\\*** home.", "a typed star is a star");
    for _ in 0.."runss*".len() {
        harness.key_press(egui::Key::Backspace);
        harness.run_steps(1);
    }
    harness.run_steps(2);
    assert_eq!(harness.state().session.script.elements[1].text, "She  home.", "the emptied markers go too");
    harness.key_press(egui::Key::ArrowLeft);
    harness.run_steps(2);
    assert_eq!(harness.state().session.caret.offset, "She".len());
}

/// A scene whose last speech the page breaks inside.
fn split_speech_script() -> String {
    let mut script = String::from("INT. HUT - DAY\n\n");
    for n in 1..=24 {
        script.push_str(&format!("Line {n} of the action.\n\n"));
    }
    script.push_str("NORA\n");
    script.push_str(&"The wind has not stopped for a week. Nobody comes up the road. ".repeat(12));
    script.push('\n');
    script
}

#[test]
fn page_view_continues_a_split_speech_on_the_next_sheet() {
    let (mut harness, _file) = harness(&split_speech_script());
    let speech = harness.state().session.script.elements.len() - 1;
    let split = harness.state_mut().session.shown_pages().pages.iter().find_map(|p| p.start.filter(|(e, n)| *e == speech && *n > 0));
    assert!(split.is_some(), "the page breaks inside the speech");
    harness.state_mut().editor.pending_focus = Some((speech, 0));
    harness.run_steps(4);
    // One row at 100 %: a sixth of an inch at 96 pixels to the inch.
    let row = 16.0;
    let rect = harness.state().editor.field_rect(speech).expect("drawn");
    let lines = 12 * 62 / 35 + 2;
    assert!(rect.height() > (lines as f32 + 10.0) * row, "its lines sit on two sheets: {} high", rect.height());
    // In draft view, a page-break mark inside it instead: two rows.
    harness.state_mut().prefs.update(|p| p.view.page_view = false);
    harness.run_steps(4);
    let draft = harness.state().editor.field_rect(speech).expect("drawn");
    assert!(draft.height() < rect.height(), "draft view is shorter");
}

#[test]
fn focus_mode_shows_only_the_script_and_any_error() {
    let (mut harness, _file) = harness("INT. A - DAY\n\nNORA\nHello.\n");
    harness.state_mut().prefs.update(|p| p.view.navigator = true);
    harness.run_steps(3);
    let shows = |harness: &Harness<'static, StorytellerApp>, id: &str| harness.state().automation.find(id).is_some();
    assert!(shows(&harness, "toolbar.navigator") && shows(&harness, "status.hint") && shows(&harness, "navigator.scene.0"));

    harness.state_mut().queued.push("view.focus".into());
    harness.run_steps(4);
    assert!(harness.state().checked("view.focus") == Some(true));
    for id in ["toolbar.navigator", "toolbar.view.pages", "status.hint", "navigator.scene.0"] {
        assert!(!shows(&harness, id), "{id} is hidden in focus mode");
    }
    assert!(harness.state().prefs.get().view.navigator, "the navigator's own setting is left as it was");

    // An error brings the status bar back, so it is read.
    harness.state_mut().error = Some("The script could not be saved.".into());
    harness.run_steps(3);
    assert!(shows(&harness, "status.hint"), "the status bar shows the error");
    harness.state_mut().error = None;

    harness.state_mut().queued.push("view.focus".into());
    harness.run_steps(4);
    assert!(shows(&harness, "toolbar.navigator") && shows(&harness, "status.hint") && shows(&harness, "navigator.scene.0"));
}

#[test]
fn a_writing_goal_counts_from_when_it_was_set() {
    let (mut harness, _file) = harness("INT. A - DAY\n\nNORA\nHello there.\n");
    harness.run_steps(3);
    let goal = |harness: &Harness<'static, StorytellerApp>| harness.state().automation.find("status.goal").map(|w| w.label.clone());
    assert_eq!(goal(&harness), None, "no goal, no line");

    harness.state_mut().queued.push("app.writing_goal".into());
    harness.run_steps(3);
    assert!(harness.state().automation.find("dialog.goal.amount").is_some(), "the dialog opens");
    harness.state_mut().goal_dialog = None;

    harness.state_mut().prefs.update(|p| p.general.writing_goal = crate::prefs::WritingGoal { amount: 5, unit: crate::prefs::GoalUnit::Words });
    harness.state_mut().goal_start = None;
    harness.run_steps(3);
    assert_eq!(goal(&harness).as_deref(), Some("Goal: 0 of 5 words"), "the words already there do not count");

    let app = harness.state_mut();
    let end = app.session.script.elements.len() - 1;
    app.run(
        "edit.paste_screenplay",
        super::params(&[("index", serde_json::json!(end)), ("text", serde_json::json!("\n\nShe waits by the door, then goes out.\n"))]),
    );
    harness.run_steps(3);
    assert_eq!(goal(&harness).as_deref(), Some("Goal reached: 8 of 5 words"));

    // A new script counts from nothing again (this one counts as saved, so nothing asks).
    harness.state_mut().session.dirty = false;
    harness.state_mut().queued.push("file.new".into());
    harness.run_steps(4);
    assert_eq!(goal(&harness).as_deref(), Some("Goal: 0 of 5 words"));
}

#[test]
fn tag_as_tags_the_caret_word_and_the_scene_lists_it() {
    let (mut harness, _file) = harness("INT. HUT - DAY\n\nNora trims the lantern.\n");
    harness.run_steps(3);
    let action = harness.state().session.script.elements.iter().position(|e| e.text.starts_with("Nora")).unwrap();
    let at = harness.state().session.script.elements[action].text.find("lantern").unwrap() + 2;
    // The caret in the word, with nothing selected (the editor's own cursor elsewhere).
    harness.state_mut().editor.cursor = None;
    harness.state_mut().session.caret = storyteller_engine::Caret { element: action, offset: at };
    harness.state_mut().open_tag_dialog();
    harness.run_steps(3);
    let draft = harness.state().tag_dialog.as_ref().expect("the dialog opens");
    assert_eq!(draft.name, "lantern", "the caret's word");
    assert_eq!(draft.what, "“lantern”");
    harness.state_mut().tag_dialog.as_mut().unwrap().category = "Hand props".into();
    let ok = harness.state().automation.find("dialog.tag.ok").map(|w| w.rect.center()).unwrap();
    let press = |pressed| egui::Event::PointerButton { pos: ok, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    harness.input_mut().events.extend([egui::Event::PointerMoved(ok), press(true)]);
    harness.step();
    harness.input_mut().events.push(press(false));
    harness.run_steps(4);
    assert!(harness.state().tag_dialog.is_none(), "it closes");
    let script = &harness.state().session.script;
    assert_eq!(script.breakdown.elements.len(), 1);
    assert_eq!(script.elements[action].tags[0].range, Some((15, 22)));
    assert_eq!(script.scene_breakdown(0)[0].name, "lantern");

    // On a scene heading with nothing selected, the scene itself.
    harness.state_mut().editor.cursor = None;
    harness.state_mut().session.caret = storyteller_engine::Caret { element: 0, offset: 0 };
    harness.state_mut().open_tag_dialog();
    let draft = harness.state().tag_dialog.as_ref().unwrap();
    assert_eq!((draft.range, draft.what.as_str()), (None, "The whole scene"));
}
