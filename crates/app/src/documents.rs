//! Opening, saving, exporting and recovery copies.

use super::*;
use crate::file_window::Ask;
use storyteller_engine::files::FileProblem;

impl StorytellerApp {
    pub(super) fn open_path(&mut self, path: &Path) {
        let mut params = Map::new();
        params.insert("path".into(), json!(path.display().to_string()));
        if let Err(error) = self.try_run("file.open", params) {
            self.error = Some(crate::messages::open_failed(path, error.file_problem(), &error.to_string()));
            return;
        }
        let shown = path.display().to_string();
        self.recent.push(&shown);
        self.after_open();
    }

    /// The view settings a script is shown with, from the app's settings.
    pub(super) fn view_into_session(&mut self) {
        let view = &self.prefs.get().view;
        self.session.layout.show_scene_numbers = view.scene_numbers;
        self.session.show_revisions = view.revisions;
        self.session.page_colours = view.page_colours;
        self.session.show_outline = view.outline;
        self.session.tab_opens_extensions = self.prefs.get().general.tab_opens_extensions;
    }

    /// Another script has taken the open one's place, which was saved, or which the writer chose
    /// not to save: only now does its recovery copy go.
    pub(super) fn after_open(&mut self) {
        self.forget_recovery();
        self.recovery_name = self.fresh_recovery_name();
        // A writing goal counts from the script now open.
        self.goal_start = None;
        self.goal_words = None;
        self.view_into_session();
        self.session.invalidate_layout();
        self.editor = EditorState::default();
        self.editor.pending_focus = Some((0, 0));
        self.discard_confirmed = None;
        // Those questions were about the script before.
        self.replace = None;
        self.set_aside = None;
        self.set_aside_agreed = None;
        self.sample = false;
        // The sample's line goes with the sample (open_sample sets it again after this).
        if self.status == sample::SAMPLE_LINE {
            self.status.clear();
        }
    }

    /// Save, asking for a path when there is none (or `as_new`). Returns whether it saved; while
    /// the save window asks, it has not.
    pub(super) fn save(&mut self, as_new: bool) -> bool {
        match &self.session.path {
            Some(path) if !as_new => {
                let path = path.clone();
                self.save_at(path)
            }
            _ => {
                self.ask_where_to_save();
                false
            }
        }
    }

    fn ask_where_to_save(&mut self) {
        let preferred = self.preferred_extension();
        let name = self.session.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| {
            let stem = if self.showing_sample() { sample::SAMPLE_NAME } else { "Untitled" };
            format!("{stem}.{preferred}")
        });
        // The working format the writer chose comes first; the others stay one click away.
        let mut formats = vec![("Method Storyteller Package", "mstory"), ("Open Screenplay Format", "osf"), ("Fountain", "fountain")];
        formats.sort_by_key(|(_, ext)| *ext != preferred);
        let dialog = formats
            .into_iter()
            .fold(rfd::AsyncFileDialog::new(), |dialog, (name, ext)| dialog.add_filter(name, &[ext]))
            .add_filter("Open Screenplay Format, in a ZIP archive", &["fadein"])
            .add_filter("FDX", &["fdx"])
            .set_file_name(name);
        self.ask_for_file(Ask::Save(dialog), AfterFile::Save);
    }

    /// Shows the system's Open or Save window; `after` is done with the file chosen, in a later
    /// frame. One at a time: until it is answered, nothing else the app is asked to do is done.
    pub(super) fn ask_for_file(&mut self, ask: Ask, after: AfterFile) {
        if self.file_window.is_some() {
            return;
        }
        // Whatever happens under the window, the script as it is now is kept.
        self.keep_recovery_copy();
        let (sender, answer) = std::sync::mpsc::channel();
        self.file_window = Some(FileWindow { answer, after });
        // The menu bar changes with it, in the next frame.
        self.ctx.request_repaint();
        #[cfg(not(test))]
        crate::file_window::show(ask, sender, self.ctx.clone());
        #[cfg(test)]
        {
            drop(ask);
            self.test_file_window = Some(sender);
        }
    }

    /// Does what a file window was asked for, once it is answered.
    pub(super) fn take_file_answer(&mut self, ctx: &egui::Context) {
        let Some(window) = &self.file_window else { return };
        let path = match window.answer.try_recv() {
            Ok(path) => path,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => None,
        };
        let Some(FileWindow { after, .. }) = self.file_window.take() else { return };
        ctx.request_repaint();
        // Cancelled: a question about unsaved changes that led here is asked again.
        let Some(path) = path else { return };
        match after {
            AfterFile::Open => self.open_path(&path),
            AfterFile::Save => {
                if self.save_at(path)
                    && let Some(action) = self.prompt.take()
                {
                    self.perform(ctx, action);
                }
            }
            AfterFile::Run(id, mut params) => {
                params.insert("path".into(), json!(path.display().to_string()));
                self.run(&id, params);
            }
            AfterFile::ExportPdf(mut params) => {
                params.insert("path".into(), json!(path.display().to_string()));
                self.export_pdf_to(&params);
            }
        }
    }

    /// Saves to `path`, with an ending when it has none, asking before that replaces a file.
    /// Returns whether it saved.
    fn save_at(&mut self, mut path: PathBuf) -> bool {
        if path.extension().is_none() {
            path.set_extension(self.preferred_extension());
            // The save window asked about the name as typed, not about this one.
            if path.exists() {
                self.replace = Some(path);
                return false;
            }
        }
        self.save_to(&path)
    }

    /// Saves to `path`, whatever is there. Returns whether it saved.
    fn save_to(&mut self, path: &Path) -> bool {
        let old_stem = Some(self.recovery_name.clone());
        let mut params = Map::new();
        params.insert("path".into(), json!(path.display().to_string()));
        if let Some((agreed, blocks)) = &self.set_aside_agreed
            && agreed == path
            && self.session.script.set_aside().all(|block| blocks.contains(block))
        {
            params.insert("drop_set_aside".into(), json!(true));
        }
        if let Err(error) = self.try_run("file.save_as", params) {
            if error.file_problem() == Some(FileProblem::SetAside) {
                self.set_aside = Some(path.to_path_buf());
                self.ctx.request_repaint();
                return false;
            }
            self.error = Some(crate::messages::save_failed(path, error.file_problem(), &error.to_string()));
        }
        let saved = self.error.is_none() && !self.session.dirty;
        if saved {
            // Saved under its (possibly new) name: an earlier copy under the old name goes too.
            if let (Some(dir), Some(old)) = (&self.recovery_dir, &old_stem) {
                crate::recovery::forget(dir, old);
            }
            self.recovery_name = self.fresh_recovery_name();
            let shown = path.display().to_string();
            self.recent.push(&shown);
        }
        saved
    }

    /// Asks before a save replaces a file the save window did not ask about. Only Replace does it;
    /// a question about unsaved changes that led here waits behind this one.
    pub(super) fn replace_prompt(&mut self, ctx: &egui::Context) {
        let Some(path) = self.replace.clone() else { return };
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut answer = None;
        egui::Modal::new(egui::Id::unique("storyteller.replace")).frame(theme::modal_frame(&ctx.global_style())).show(ctx, |ui| {
            ui.heading("Replace the file?");
            ui.label(format!("“{name}” already exists in that folder. Replacing it cannot be undone."));
            ui.add_space(theme::SPACE_2);
            ui.horizontal(|ui| {
                for (id, label) in [("replace", "Replace"), ("cancel", "Cancel")] {
                    let response = ui.button(label);
                    self.automation.add(format!("replace.{id}"), "button", label, &response);
                    if response.clicked() {
                        answer = Some(id);
                    }
                }
            });
        });
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            answer = Some("cancel");
        }
        if answer.is_none() {
            return;
        }
        self.replace = None;
        if answer == Some("replace")
            && self.save_to(&path)
            && let Some(action) = self.prompt.take()
        {
            self.perform(ctx, action);
        }
        ctx.request_repaint();
    }

    /// Asks before a save drops the script's set-aside text. Only Save Without It does; a question
    /// about unsaved changes that led here waits behind this one.
    pub(super) fn set_aside_prompt(&mut self, ctx: &egui::Context) {
        let Some(path) = self.set_aside.clone() else { return };
        // Nor does that key, held down.
        ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { key: egui::Key::Enter | egui::Key::Space, repeat: true, .. })));
        let kind = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let mut answer = None;
        egui::Modal::new(egui::Id::unique("storyteller.set_aside")).frame(theme::modal_frame(&ctx.global_style())).show(ctx, |ui| {
            ui.heading("Save without the set-aside text?");
            ui.label(format!(
                "This script has text set aside between /* and */. A .{kind} file won't keep it. To keep it, cancel, then use File > Save As… and choose Fountain."
            ));
            ui.add_space(theme::SPACE_2);
            ui.horizontal(|ui| {
                let buttons = [("cancel", "Cancel"), ("save", "Save Without It")].map(|(id, label)| {
                    let response = ui.button(label);
                    self.automation.add(format!("set_aside.{id}"), "button", label, &response);
                    if response.clicked() {
                        answer = Some(id);
                    }
                    response
                });
                // Cancel is the default: it has the focus unless the other button does.
                if let [cancel, save] = &buttons
                    && !cancel.has_focus()
                    && !save.has_focus()
                {
                    cancel.request_focus();
                }
            });
        });
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            answer = Some("cancel");
        }
        if answer.is_none() {
            return;
        }
        self.set_aside = None;
        if answer == Some("save") {
            self.set_aside_agreed = Some((path.clone(), self.session.script.set_aside().cloned().collect()));
            if !self.save_to(&path) {
                self.set_aside_agreed = None;
            } else if let Some(action) = self.prompt.take() {
                self.perform(ctx, action);
            }
        }
        ctx.request_repaint();
    }

    /// A file opened from the Finder while the app runs, after asking about unsaved changes.
    /// Waits while a question is already on screen.
    pub(super) fn open_from_finder(&mut self, ctx: &egui::Context) {
        if self.prompt.is_some() || self.replace.is_some() || self.set_aside.is_some() || self.file_window.is_some() {
            return;
        }
        if let Some(path) = self.first_from_finder() {
            self.guard_unsaved(ctx, Pending::Open(Some(path)));
        }
    }

    /// The first of the files opened from the Finder. The window holds one script, so any
    /// others are named in the status line rather than dropped silently.
    pub(super) fn first_from_finder(&mut self) -> Option<PathBuf> {
        let mut paths = storyteller_platform::take().into_iter();
        let first = paths.next()?;
        let others: Vec<String> =
            paths.map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string())).collect();
        if !others.is_empty() {
            self.status = format!("One script at a time: opened the first. Not opened: {}.", others.join(", "));
        }
        Some(first)
    }

    /// The extension new scripts are saved with: the writer's choice of working format.
    pub(super) fn preferred_extension(&self) -> &'static str {
        match self.prefs.get().general.new_script_format.as_str() {
            "osf" => "osf",
            "fountain" => "fountain",
            _ => "mstory",
        }
    }

    /// Asks where to save an export named after the script and then `suffix`, such as
    /// `Field Station Scenes.csv`, and does `after` there.
    pub(super) fn ask_where_to_export(&mut self, suffix: &str, extension: &str, after: AfterFile) {
        let stem =
            self.session.path.as_ref().and_then(|p| p.file_stem()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Untitled".into());
        let name = if suffix.is_empty() { format!("{stem}.{extension}") } else { format!("{stem} {suffix}.{extension}") };
        self.ask_for_file(Ask::Save(rfd::AsyncFileDialog::new().add_filter(extension, &[extension]).set_file_name(name)), after);
    }

    /// File > Export Plain Text…
    pub(super) fn export_text(&mut self) {
        self.ask_where_to_export("", "txt", AfterFile::Run("file.export_text".into(), Map::new()));
    }

    /// File > Export for Method Schedule…
    pub(super) fn export_scenes(&mut self) {
        self.ask_where_to_export("", storyteller_engine::scenes_file::EXTENSION, AfterFile::Run("file.export_scenes".into(), Map::new()));
    }

    pub(super) fn export(&mut self, format: FileFormat) {
        let id = match format {
            FileFormat::Pdf => "file.export_pdf",
            FileFormat::Fdx => "file.export_fdx",
            FileFormat::Fountain => "file.export_fountain",
            FileFormat::Osf | FileFormat::FadeIn | FileFormat::Mstory => "file.export_osf",
        };
        self.ask_where_to_export("", format.extension(), AfterFile::Run(id.into(), Map::new()));
    }

    pub(super) fn autosave(&mut self) {
        if self.last_autosave.elapsed() >= AUTOSAVE_EVERY {
            self.keep_recovery_copy();
        }
    }

    /// Writes the recovery copy now, if anything is unsaved.
    pub(super) fn keep_recovery_copy(&mut self) {
        if !self.session.dirty {
            return;
        }
        self.last_autosave = Instant::now();
        let Some(dir) = self.recovery_dir.clone() else { return };
        let _ = crate::recovery::write(&dir, &self.recovery_name, &self.session.script, &self.session.layout);
    }

    /// Looks for a recovery copy to offer; whether there is one.
    pub(super) fn find_recovery(&mut self) -> bool {
        self.recovered = self.recovery_dir.as_deref().and_then(|dir| crate::recovery::waiting(dir).into_iter().next());
        self.recovered.is_some()
    }

    /// A recovery name for the open script: its file's name, or Untitled, never one a copy
    /// still waiting to be answered has.
    pub(super) fn fresh_recovery_name(&self) -> String {
        let stem =
            self.session.path.as_ref().and_then(|p| p.file_stem()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Untitled".into());
        match &self.recovery_dir {
            Some(dir) => crate::recovery::free_name(dir, &stem),
            None => stem,
        }
    }

    /// The open script's changes are deliberately thrown away: its copy goes.
    pub(super) fn forget_recovery(&self) {
        if let Some(dir) = &self.recovery_dir {
            crate::recovery::forget(dir, &self.recovery_name);
        }
    }

    /// At launch, a recovery copy left by a launch that ended without saving: open it as an
    /// unsaved script, throw it away, or leave it for later.
    pub(super) fn recovery_prompt(&mut self, ctx: &egui::Context) {
        let Some(copy) = self.recovered.clone() else { return };
        if self.prompt.is_some() || self.replace.is_some() || self.set_aside.is_some() || self.file_window.is_some() {
            return;
        }
        let name = crate::recovery::name_of(&copy);
        let mut answer = None;
        egui::Modal::new(egui::Id::unique("storyteller.recovery")).frame(theme::modal_frame(&ctx.global_style())).show(ctx, |ui| {
            ui.heading("Recover unsaved changes?");
            ui.label(format!("Method Storyteller closed without saving the changes to “{name}”. A copy of them was kept."));
            ui.add_space(theme::SPACE_2);
            ui.horizontal(|ui| {
                for (id, label) in [("open", "Open the Copy"), ("discard", "Throw It Away"), ("later", "Later")] {
                    let response = ui.button(label);
                    self.automation.add(format!("recovery.{id}"), "button", label, &response);
                    if response.clicked() {
                        answer = Some(id);
                    }
                }
            });
        });
        match answer {
            Some("open") => {
                self.recovered = None;
                let copy = crate::recovery::set_apart(copy);
                let name = crate::recovery::name_of(&copy);
                match crate::recovery::open(&copy) {
                    Ok(script) => {
                        self.session = Session::new(script);
                        self.session.dirty = true;
                        self.after_open();
                        // The copy stays, and this script's copies go on under its name, until
                        // the work is saved or thrown away: nothing is unprotected meanwhile.
                        self.recovery_name = name.clone();
                        self.status = format!("Recovered “{name}”: save it to keep it (File > Save As…).");
                    }
                    Err(error) => self.error = Some(crate::messages::open_failed(&copy, Some(error.problem()), &error.to_string())),
                }
            }
            Some("discard") => {
                self.recovered = None;
                let copy = crate::recovery::set_apart(copy);
                if let Some(dir) = copy.parent() {
                    crate::recovery::forget(dir, &crate::recovery::name_of(&copy));
                }
            }
            Some(_) => self.recovered = None,
            None => {}
        }
    }
}
