#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

//! The CLI's commands with their options: `info --json` (one JSON object with the same counts as
//! the text) and `pdf --watermark`.

use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;

const BIN: &str = env!("CARGO_BIN_EXE_method-storyteller");

fn fixture() -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../core/tests/fixtures/lighthouse.fountain").display().to_string()
}

fn run_info(args: &[&str]) -> String {
    let output = Command::new(BIN).arg("info").args(args).output().expect("binary runs");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn info_json_has_pages_scenes_and_characters() {
    let fixture = fixture();
    let text = run_info(&[&fixture, "--json"]);
    assert_eq!(text.lines().count(), 1, "one object on one line");
    let info: Value = serde_json::from_str(&text).unwrap();
    let object = info.as_object().unwrap();
    assert_eq!(object.keys().collect::<Vec<_>>(), ["characters", "pages", "scenes"]);

    let pages = info["pages"].as_u64().unwrap();
    assert!(pages >= 1);
    let scenes = info["scenes"].as_array().unwrap();
    assert!(!scenes.is_empty());
    for scene in scenes {
        assert!(scene["number"].is_null() || scene["number"].is_string(), "{scene}");
        assert!(scene["heading"].as_str().is_some_and(|h| !h.is_empty()), "{scene}");
        let page = scene["page"].as_u64().unwrap();
        assert!((1..=pages).contains(&page), "{scene}");
    }
    let characters = info["characters"].as_array().unwrap();
    assert!(!characters.is_empty());
    let speeches: Vec<u64> = characters.iter().map(|c| c["speeches"].as_u64().unwrap()).collect();
    assert!(speeches.windows(2).all(|w| w[0] >= w[1]), "most speeches first: {speeches:?}");

    // The same numbers as the text output.
    let plain = run_info(&[&fixture]);
    assert!(plain.contains(&format!("{pages} pages, {} scenes", scenes.len())), "{plain}");
    for character in characters {
        let name = character["name"].as_str().unwrap();
        let count = character["speeches"].as_u64().unwrap();
        assert!(plain.lines().any(|l| l.trim_start().starts_with(name) && l.contains(&format!(" {count} speech"))), "{name} {count} in {plain}");
    }
}

#[test]
fn info_without_the_flag_is_text() {
    let plain = run_info(&[&fixture()]);
    assert!(serde_json::from_str::<Value>(&plain).is_err());
    assert!(plain.contains(" pages, "));
}

#[test]
fn pdf_takes_a_watermark_before_or_after_the_output() {
    let dir = std::env::temp_dir().join(format!("storyteller-cli-watermark-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let fixture = fixture();
    let plain = dir.join("plain.pdf");
    let after = dir.join("after.pdf");
    let before = dir.join("before.pdf");
    let pdf = |args: &[&str]| {
        let output = Command::new(BIN).arg("pdf").args(args).output().expect("binary runs");
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    };
    pdf(&[&fixture, plain.to_str().unwrap()]);
    pdf(&[&fixture, after.to_str().unwrap(), "--watermark", "READER COPY"]);
    pdf(&[&fixture, "--watermark", "READER COPY", before.to_str().unwrap()]);
    let (plain, after, before) = (std::fs::read(plain).unwrap(), std::fs::read(after).unwrap(), std::fs::read(before).unwrap());
    assert_ne!(plain, after, "the watermark is drawn");
    assert_eq!(after.len(), before.len(), "the flag's place does not matter");
    let missing = Command::new(BIN).args(["pdf", &fixture, "--watermark"]).output().unwrap();
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("--watermark needs"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn set_aside_text_is_never_dropped_silently() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("set-aside");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("Pilot.fountain");
    std::fs::write(&script, "INT. A - DAY\n\n/* Kept for later. */\n\nOne.\n").unwrap();
    let (converted, saved) = (dir.join("Pilot.osf"), dir.join("Pilot.mstory"));
    // A conversion leaves the script there, and says what the copy lacks.
    let output = Command::new(BIN).arg("convert").args([&script, &converted]).output().unwrap();
    assert!(output.status.success() && String::from_utf8_lossy(&output.stderr).contains("set-aside text"));
    // A save is refused.
    let output = Command::new(BIN).arg("run").arg(&script).arg("file.save_as").arg(format!("path={}", saved.display())).output().unwrap();
    assert!(!output.status.success() && String::from_utf8_lossy(&output.stderr).contains("drop_set_aside") && !saved.exists());
}

/// `run` takes the parameter its own refusal suggests.
#[test]
fn run_saves_without_set_aside_text_when_told_to() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("run-set-aside");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (script, package) = (dir.join("Pilot.fountain"), dir.join("Pilot.mstory"));
    std::fs::write(&script, "INT. A - DAY\n\nOne.\n").unwrap();
    assert!(Command::new(BIN).arg("convert").args([&script, &package]).status().unwrap().success());
    let before = std::fs::read(&package).unwrap();
    let paste = |more: &[&str]| {
        let mut command = Command::new(BIN);
        command.arg("run").arg(&package).args(["edit.paste_screenplay", "index=1", "start=4", "text=Two.\n\n/* Later. */Three."]);
        command.args(more).output().unwrap()
    };
    for more in [&[][..], &["drop_set_aside=false"]] {
        let refused = paste(more);
        assert!(!refused.status.success() && String::from_utf8_lossy(&refused.stderr).contains("drop_set_aside=true"));
        assert_eq!(std::fs::read(&package).unwrap(), before, "nothing is written");
    }
    let saved = paste(&["drop_set_aside=true"]);
    assert!(saved.status.success(), "{}", String::from_utf8_lossy(&saved.stderr));
    assert_ne!(std::fs::read(&package).unwrap(), before);
    let text = Command::new(BIN).arg("paginate").arg(&package).arg("--text").output().unwrap();
    let text = String::from_utf8_lossy(&text.stdout).into_owned();
    assert!(text.contains("Three.") && !text.contains("Later."), "{text}");
}
