//! Recovery copies: while a script has unsaved changes, a copy goes into the app's Recovery
//! folder every minute, as a package, named for the script (`Pilot.recovery.mstory`). Saving
//! the script, or choosing Don't Save, takes its copy away; a copy still there at the next
//! launch means the app closed without either, and the writer is offered it.
//!
//! 0.9.0 and earlier wrote Fountain (`Pilot.recovery.fountain`); those are still offered. A
//! package has no place for a Fountain script's boneyard, so that goes in a file beside the copy
//! (`Pilot.recovery.boneyard.json`).

use std::io::Read;
use std::path::{Path, PathBuf};

use storyteller_core::layout::Layout;
use storyteller_core::{ElementKind, MAX_INPUT_BYTES, Script};
use storyteller_engine::files::{self, FileError, FileFormat};

const SUFFIX: &str = ".recovery.mstory";
const FOUNTAIN_SUFFIX: &str = ".recovery.fountain";
const BONEYARD_SUFFIX: &str = ".recovery.boneyard.json";

/// Boneyard blocks, each with the position of the paragraph they come before. Page breaks are
/// not counted: a package keeps them on paragraphs.
type Boneyard = Vec<(usize, Vec<String>)>;

/// A file of `stem`'s copy (`Untitled` for a script never saved).
fn file(dir: &Path, stem: &str, suffix: &str) -> PathBuf {
    dir.join(format!("{stem}{suffix}"))
}

/// The script name a copy belongs to.
pub fn name_of(copy: &Path) -> String {
    let name = copy.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    [SUFFIX, FOUNTAIN_SUFFIX].iter().find_map(|s| name.strip_suffix(s)).unwrap_or(&name).to_string()
}

/// Writes the copy for `stem`, in place of any it had.
pub fn write(dir: &Path, stem: &str, script: &Script, layout: &Layout) -> Result<(), FileError> {
    std::fs::create_dir_all(dir).map_err(|source| FileError::Write { path: dir.display().to_string(), source })?;
    let package = files::encode(script, FileFormat::Mstory, layout).ok();
    // A script whose package would be over the size limit could not be opened again: its words are kept.
    let Some(package) = package.filter(|bytes| storyteller_engine::container::is_package(bytes)) else {
        files::save(script, &file(dir, stem, FOUNTAIN_SUFFIX), FileFormat::Fountain, layout)?;
        remove(dir, stem, &[SUFFIX, BONEYARD_SUFFIX]);
        return Ok(());
    };
    let boneyard = boneyard(script);
    if !boneyard.is_empty() {
        files::save_text(&file(dir, stem, BONEYARD_SUFFIX), &serde_json::json!(boneyard).to_string())?;
    }
    files::save_bytes(&file(dir, stem, SUFFIX), &package)?;
    // Only now that the new copy is there does an older one go.
    remove(dir, stem, &[FOUNTAIN_SUFFIX]);
    if boneyard.is_empty() {
        remove(dir, stem, &[BONEYARD_SUFFIX]);
    }
    Ok(())
}

/// The script in a copy.
pub fn open(copy: &Path) -> Result<Script, FileError> {
    let (mut script, _) = files::open(copy)?;
    if copy.to_string_lossy().ends_with(SUFFIX) {
        let mut json = Vec::new();
        if let Ok(kept) = std::fs::File::open(copy.with_file_name(format!("{}{BONEYARD_SUFFIX}", name_of(copy))))
            && kept.take(MAX_INPUT_BYTES as u64).read_to_end(&mut json).is_ok()
            && let Ok(boneyard) = serde_json::from_slice(&json)
        {
            put_back(&mut script, boneyard);
        }
    }
    Ok(script)
}

fn boneyard(script: &Script) -> Boneyard {
    let mut blocks = Boneyard::new();
    let mut at = 0;
    for element in &script.elements {
        if !element.boneyard.is_empty() {
            blocks.push((at, element.boneyard.clone()));
        }
        if element.kind != ElementKind::PageBreak {
            at += 1;
        }
    }
    if !script.boneyard_end.is_empty() {
        blocks.push((at, script.boneyard_end.clone()));
    }
    blocks
}

fn put_back(script: &mut Script, boneyard: Boneyard) {
    let places: Vec<usize> = script.elements.iter().enumerate().filter(|(_, e)| e.kind != ElementKind::PageBreak).map(|(i, _)| i).collect();
    for (at, blocks) in boneyard {
        match places.get(at).and_then(|&i| script.elements.get_mut(i)) {
            Some(element) => element.boneyard.extend(blocks),
            None => script.boneyard_end.extend(blocks),
        }
    }
}

fn remove(dir: &Path, stem: &str, suffixes: &[&str]) {
    for suffix in suffixes {
        let _ = std::fs::remove_file(file(dir, stem, suffix));
    }
}

/// Removes the copy for `stem`, if there is one.
pub fn forget(dir: &Path, stem: &str) {
    remove(dir, stem, &[SUFFIX, FOUNTAIN_SUFFIX, BONEYARD_SUFFIX]);
}

/// Gives a copy a name no other copy has, so that opening it or throwing it away leaves the others
/// alone; returns where it now is. Two share a name when an earlier version, which looks only for
/// Fountain copies, ran after this one: the Fountain copy is the one renamed, and not to `stem 2`,
/// which the open script may be keeping for its own copy.
pub fn set_apart(copy: PathBuf) -> PathBuf {
    let Some(dir) = copy.parent() else { return copy };
    let name = name_of(&copy);
    let (package, fountain) = (file(dir, &name, SUFFIX), file(dir, &name, FOUNTAIN_SUFFIX));
    if !package.exists() || !fountain.exists() {
        return copy;
    }
    let apart = file(dir, &free_name(dir, &format!("{name} (Fountain copy)")), FOUNTAIN_SUFFIX);
    let moved = std::fs::rename(&fountain, &apart).is_ok();
    if moved && copy == fountain { apart } else { copy }
}

/// A name for a script's copy that no copy waiting in `dir` has: `stem`, or `stem 2`, `stem 3` …
/// so a new script's copies never write over one still waiting to be answered.
pub fn free_name(dir: &Path, stem: &str) -> String {
    let free = |name: &str| [SUFFIX, FOUNTAIN_SUFFIX].iter().all(|suffix| !file(dir, name, suffix).exists());
    if free(stem) {
        return stem.to_string();
    }
    (2..).map(|n| format!("{stem} {n}")).find(|name| free(name)).unwrap_or_else(|| stem.to_string())
}

/// The copies waiting in `dir`, newest first.
pub fn waiting(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut copies: Vec<(std::time::SystemTime, PathBuf)> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| [SUFFIX, FOUNTAIN_SUFFIX].iter().any(|s| n.to_string_lossy().ends_with(s))) && p.is_file())
        .map(|p| (std::fs::metadata(&p).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH), p))
        .collect();
    copies.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    copies.into_iter().map(|(_, p)| p).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script(text: &str) -> Script {
        storyteller_core::fountain::parse(text).unwrap()
    }

    fn names(dir: &Path) -> Vec<String> {
        waiting(dir).iter().map(|p| name_of(p)).collect()
    }

    #[test]
    fn copies_are_written_found_and_forgotten() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("Recovery");
        assert!(waiting(&folder).is_empty(), "no folder, nothing waiting");
        write(&folder, "Pilot", &script("INT. HUT - DAY\n"), &Layout::default()).unwrap();
        std::fs::write(folder.join("notes.txt"), "not a copy").unwrap();
        std::fs::write(folder.join("Old.recovery.fountain"), "INT. OLD - DAY\n").unwrap();
        let mut found = names(&folder);
        found.sort();
        assert_eq!(found, ["Old", "Pilot"]);
        assert_eq!(free_name(&folder, "Pilot"), "Pilot 2", "the waiting copy's name is taken");
        assert_eq!(free_name(&folder, "Old"), "Old 2", "and an earlier version's");
        assert_eq!(free_name(&folder, "Untitled"), "Untitled");
        forget(&folder, "Pilot");
        assert_eq!(names(&folder), ["Old"]);
        assert_eq!(free_name(&folder, "Pilot"), "Pilot");
        forget(&folder, "Pilot");
        forget(&folder, "Old");
        assert!(names(&folder).is_empty());
    }

    #[test]
    fn a_new_copy_takes_the_place_of_an_earlier_versions() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(file(dir.path(), "Pilot", FOUNTAIN_SUFFIX), "INT. OLD - DAY\n").unwrap();
        write(dir.path(), "Pilot", &script("INT. NEW - DAY\n"), &Layout::default()).unwrap();
        let found = waiting(dir.path());
        assert_eq!(found, [file(dir.path(), "Pilot", SUFFIX)]);
        assert_eq!(open(&found[0]).unwrap().elements[0].text, "INT. NEW - DAY");
    }

    #[test]
    fn a_copy_keeps_the_boneyard() {
        let dir = tempfile::tempdir().unwrap();
        let text = "INT. A - DAY\n\n/* Set aside. */\n\nOne.\n\n===\n\n===\n\n/* Again. */\n\nTwo.\n\n/* The end. */\n";
        let before = script(text);
        assert!(before.elements.iter().any(|e| !e.boneyard.is_empty()) && !before.boneyard_end.is_empty());
        write(dir.path(), "Pilot", &before, &Layout::default()).unwrap();
        let after = open(&file(dir.path(), "Pilot", SUFFIX)).unwrap();
        let kept = |s: &Script| (boneyard(s), s.boneyard_end.clone());
        assert_eq!(kept(&after), kept(&before));
        // Nothing set aside any more: none comes back.
        write(dir.path(), "Pilot", &script("INT. A - DAY\n"), &Layout::default()).unwrap();
        assert!(boneyard(&open(&file(dir.path(), "Pilot", SUFFIX)).unwrap()).is_empty());
        // A damaged list costs only the list.
        write(dir.path(), "Pilot", &before, &Layout::default()).unwrap();
        std::fs::write(file(dir.path(), "Pilot", BONEYARD_SUFFIX), "[[999999, [\"/* x */\"]], 3").unwrap();
        assert_eq!(open(&file(dir.path(), "Pilot", SUFFIX)).unwrap().elements[1].text, "One.");
        forget(dir.path(), "Pilot");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_script_too_large_for_a_package_keeps_its_words() {
        let dir = tempfile::tempdir().unwrap();
        let mut long = script("INT. A - DAY\n\nOne.\n");
        // Each & takes five bytes in the package and one in Fountain.
        long.elements[1].text = "&".repeat(MAX_INPUT_BYTES / 4);
        write(dir.path(), "Pilot", &long, &Layout::default()).unwrap();
        let found = waiting(dir.path());
        assert_eq!(found, [file(dir.path(), "Pilot", FOUNTAIN_SUFFIX)]);
        assert_eq!(std::fs::read_to_string(&found[0]).unwrap().matches('&').count(), MAX_INPUT_BYTES / 4);
    }

    #[test]
    fn two_copies_with_one_name_are_kept_apart() {
        for fountain_first in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let (package, fountain) = (file(dir.path(), "Pilot", SUFFIX), file(dir.path(), "Pilot", FOUNTAIN_SUFFIX));
            write(dir.path(), "Pilot", &script("INT. NEW - DAY\n"), &Layout::default()).unwrap();
            std::fs::write(&fountain, "INT. OLD - DAY\n").unwrap();
            let (opened, heading) = if fountain_first { (fountain, "INT. OLD - DAY") } else { (package, "INT. NEW - DAY") };
            let opened = set_apart(opened);
            assert_eq!(open(&opened).unwrap().elements[0].text, heading);
            forget(dir.path(), &name_of(&opened));
            assert_eq!(waiting(dir.path()).len(), 1, "the other is still waiting");
        }
    }
}
