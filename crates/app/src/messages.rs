//! What the app says when something is empty or goes wrong, in the family voice (docs/BRAND.md):
//! plain, specific, what happened and what to do next. No exclamation marks, no em dashes.

use std::path::Path;

use storyteller_engine::files::FileProblem;

/// The navigator with no scenes in the script.
pub const NO_SCENES_TITLE: &str = "No scenes yet";
pub const NO_SCENES_BODY: &str = "Start a line with INT. or EXT. and it appears here as a scene.";

/// Go To with no bookmarks in the script.
pub const NO_BOOKMARKS: &str = "No bookmarks yet. Edit > Add Bookmark… marks the paragraph you are in.";

/// Bold, Italic, Underline, Mark Revised or Clear Revised with a selection across paragraphs.
pub const WITHIN_ONE_PARAGRAPH: &str = "Select within one paragraph to use this.";

/// The first line of an empty script, where the page would otherwise show only "Scene Heading".
pub const EMPTY_SCRIPT_HINT: &str = "Scene Heading: start with INT. or EXT.";

/// The find bar when nothing matches.
pub fn nothing_found(text: &str) -> String {
    format!("No matches for “{text}”")
}

/// A file that did not open. `problem` is the kind of trouble, from the error's type;
/// `detail` is its text, shown only when the kind says nothing more specific.
pub fn open_failed(path: &Path, problem: Option<FileProblem>, detail: &str) -> String {
    let name = file_name(path);
    let reason = match problem.unwrap_or(FileProblem::Other) {
        FileProblem::NotFound => "The file is not there any more; it may have been moved or renamed.".to_string(),
        FileProblem::PermissionDenied => "This computer does not let Method Storyteller read it.".to_string(),
        FileProblem::Pdf => "A PDF is a printed script. Open the .fountain, .osf or .fdx it was made from.".to_string(),
        FileProblem::TooLarge => format!("{}.", capitalized(detail)),
        FileProblem::NotAScript => format!("It is not a script Method Storyteller can read ({detail})."),
        FileProblem::StorageFull | FileProblem::ReadOnly | FileProblem::SetAside | FileProblem::Other => format!("({detail})"),
    };
    format!("“{name}” did not open. {reason}")
}

/// A save that failed. The script is still open, so say so and point at Save As.
pub fn save_failed(path: &Path, problem: Option<FileProblem>, detail: &str) -> String {
    let name = file_name(path);
    let reason = match problem.unwrap_or(FileProblem::Other) {
        FileProblem::PermissionDenied => "The folder does not allow changes.".to_string(),
        FileProblem::StorageFull => "The disk is full.".to_string(),
        FileProblem::ReadOnly => "The disk is read-only.".to_string(),
        FileProblem::NotFound => "The folder is not there any more.".to_string(),
        _ => format!("({detail})"),
    };
    format!("“{name}” was not saved. {reason} Your changes are still here: use Save As to save them somewhere else.")
}

/// An update check that failed.
pub fn update_check_failed(detail: Option<&str>) -> String {
    match detail.map(str::trim).filter(|d| !d.is_empty()) {
        Some(detail) => format!("Could not check for updates ({detail}). Help > Check for Updates tries again."),
        None => "Could not check for updates. Help > Check for Updates tries again.".to_string(),
    }
}

/// An update whose code signature is not this app's was refused.
pub const UPDATE_SIGNATURE_REFUSED: &str = "The update was not installed: its code signature does not match this copy of Method Storyteller, so it may not come from us. Your copy is unchanged. Download the current version from methodstoryteller.com.";

/// An update that downloaded but would not install.
pub fn update_install_failed(detail: Option<&str>) -> String {
    match detail {
        Some(detail) => format!("The update did not install ({detail}). It is still ready: Restart to Update tries again."),
        None => "The update did not install. It is still ready: Restart to Update tries again.".to_string(),
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every message stays in the family voice.
    fn voice(text: &str) {
        assert!(!text.contains('!'), "no exclamation marks: {text}");
        assert!(!text.contains('—'), "no em dashes: {text}");
    }

    #[test]
    fn open_failures_say_what_happened() {
        let path = Path::new("/scripts/Field Station.fdx");
        let missing = open_failed(path, Some(FileProblem::NotFound), "could not read /scripts/Field Station.fdx: os error 2");
        assert_eq!(missing, "“Field Station.fdx” did not open. The file is not there any more; it may have been moved or renamed.");
        let pdf = open_failed(Path::new("draft.pdf"), Some(FileProblem::Pdf), "scripts cannot be opened from PDF");
        assert!(pdf.contains("A PDF is a printed script"), "{pdf}");
        let big = open_failed(path, Some(FileProblem::TooLarge), "the file is larger than the 32 MiB limit");
        assert!(big.ends_with("The file is larger than the 32 MiB limit."), "{big}");
        let broken = open_failed(path, Some(FileProblem::NotAScript), "the XML is damaged: unexpected end");
        assert!(broken.contains("not a script Method Storyteller can read (the XML is damaged"), "{broken}");
        let odd = open_failed(path, None, "something odd");
        assert_eq!(odd, "“Field Station.fdx” did not open. (something odd)");
        for text in [missing, pdf, big, broken, odd] {
            voice(&text);
        }
    }

    #[test]
    fn save_failures_keep_the_work_and_point_at_save_as() {
        let path = Path::new("/locked/Field Station.fountain");
        let denied = save_failed(path, Some(FileProblem::PermissionDenied), "could not save /locked/Field Station.fountain: os error 13");
        assert_eq!(
            denied,
            "“Field Station.fountain” was not saved. The folder does not allow changes. Your changes are still here: use Save As to save them somewhere else."
        );
        let full = save_failed(path, Some(FileProblem::StorageFull), "os error 28");
        assert!(full.contains("The disk is full."), "{full}");
        voice(&denied);
        voice(&full);
    }

    /// The kind decides the words: a path or a translated system message that happens to
    /// contain telling words changes nothing.
    #[test]
    fn the_text_never_steers_the_reason() {
        let path = Path::new("/scripts/permission denied no such file.fountain");
        let detail = "could not read /scripts/permission denied no such file.fountain: Accès refusé (os error 5)";
        let opened = open_failed(path, Some(FileProblem::Other), detail);
        assert!(opened.ends_with(&format!("({detail})")), "{opened}");
        let saved = save_failed(path, Some(FileProblem::Other), "No space left: Permission denied");
        assert!(!saved.contains("The disk is full") && !saved.contains("does not allow"), "{saved}");
        let denied = open_failed(Path::new("a.fountain"), Some(FileProblem::PermissionDenied), "Zugriff verweigert (os error 5)");
        assert!(denied.contains("does not let Method Storyteller read it"), "{denied}");
    }

    #[test]
    fn update_failures() {
        assert_eq!(update_check_failed(Some("offline")), "Could not check for updates (offline). Help > Check for Updates tries again.");
        assert_eq!(update_check_failed(None), "Could not check for updates. Help > Check for Updates tries again.");
        voice(&update_install_failed(Some("the disk is full")));
        assert_eq!(nothing_found("drum"), "No matches for “drum”");
        voice(NO_SCENES_BODY);
        voice(EMPTY_SCRIPT_HINT);
    }
}
