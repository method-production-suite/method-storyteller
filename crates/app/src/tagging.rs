//! Production > Tag As… (decision 31): the selected words, the word at the caret, or on a scene
//! heading the scene itself, tagged as an element of a category.

use super::*;

/// The Tag As dialog's draft.
pub(super) struct TagDraft {
    pub(super) index: usize,
    /// Bytes of the paragraph's text; `None` tags the paragraph (a scene heading: the scene).
    pub(super) range: Option<(usize, usize)>,
    /// What is being tagged, for the dialog's first line.
    pub(super) what: String,
    pub(super) category: String,
    new_category: String,
    pub(super) name: String,
    error: Option<String>,
    focused: bool,
}

impl StorytellerApp {
    /// Opens Tag As… for the selection within one paragraph, or the caret's word; on a scene
    /// heading with nothing selected, for the scene.
    pub(super) fn open_tag_dialog(&mut self) {
        if self.editor.span.is_some() {
            self.status = crate::messages::WITHIN_ONE_PARAGRAPH.to_string();
            return;
        }
        self.session.clamp_caret();
        let index = self.session.caret.element;
        let Some(element) = self.session.element(index) else { return };
        let (text, kind) = (element.text.clone(), element.kind);
        let chars: Vec<char> = text.chars().collect();
        let (mut from, mut to) = match self.editor.cursor.filter(|c| c.index == index) {
            Some(cursor) => {
                let (a, b) = cursor.ordered();
                (crate::editor::byte_to_char(&text, a), crate::editor::byte_to_char(&text, b))
            }
            None => {
                let at = crate::editor::byte_to_char(&text, self.session.caret.offset);
                (at, at)
            }
        };
        let selected = from != to;
        if !selected && kind != ElementKind::SceneHeading {
            // The word the caret is in.
            let word = |c: &char| c.is_alphanumeric() || matches!(c, '\'' | '’' | '-');
            while from > 0 && chars.get(from - 1).is_some_and(word) {
                from -= 1;
            }
            while chars.get(to).is_some_and(word) {
                to += 1;
            }
        }
        let (range, what, name) = if from == to {
            if kind != ElementKind::SceneHeading {
                self.status = "Select the words to tag first, or put the caret in a scene heading to tag the scene.".into();
                self.refocus();
                return;
            }
            (None, "The whole scene".to_string(), String::new())
        } else {
            let (start, end) = (crate::editor::char_to_byte(&text, from), crate::editor::char_to_byte(&text, to));
            let words = storyteller_core::inline::plain(text.get(start..end).unwrap_or_default()).trim().to_string();
            (Some((start, end)), format!("“{words}”"), words)
        };
        let category = self
            .last_tag_category
            .clone()
            .unwrap_or_else(|| self.session.script.breakdown.categories().first().map(|c| c.name.clone()).unwrap_or_default());
        self.tag_dialog = Some(TagDraft { index, range, what, category, new_category: String::new(), name, error: None, focused: false });
    }

    pub(super) fn tag_dialog(&mut self, ctx: &egui::Context) {
        let Some(draft) = &mut self.tag_dialog else { return };
        let categories: Vec<String> = self.session.script.breakdown.categories().into_iter().map(|c| c.name).collect();
        let mut ok = false;
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        egui::Window::new("Tag As").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_TOP, [0.0, 120.0]).show(ctx, |ui| {
            ui.label(egui::RichText::new(&draft.what).strong());
            ui.add_space(theme::SPACE_2);
            egui::Grid::new("storyteller.tag_grid").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label("Category");
                let combo =
                    egui::ComboBox::from_id_salt("storyteller.tag_category").selected_text(draft.category.as_str()).width(220.0).show_ui(ui, |ui| {
                        for name in &categories {
                            ui.selectable_value(&mut draft.category, name.clone(), name.as_str());
                        }
                    });
                self.automation.add("dialog.tag.category", "combobox", "Category", &combo.response);
                ui.end_row();
                ui.label("Or a new one");
                let new =
                    theme::field(ui, egui::TextEdit::singleline(&mut draft.new_category).hint_text("A category of your own").desired_width(220.0));
                self.automation.add("dialog.tag.new_category", "textbox", "New category", &new);
                ui.end_row();
                ui.label("Element");
                let name = theme::field(ui, egui::TextEdit::singleline(&mut draft.name).hint_text("Such as Storm lantern").desired_width(220.0));
                self.automation.add("dialog.tag.name", "textbox", "Element", &name);
                if !draft.focused {
                    name.request_focus();
                    draft.focused = true;
                }
                ok |= name.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.end_row();
            });
            if let Some(error) = &draft.error {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
            ui.add_space(theme::SPACE_2);
            ui.horizontal(|ui| {
                let tag = ui.button("Tag");
                self.automation.add("dialog.tag.ok", "button", "Tag", &tag);
                let cancel = ui.button("Cancel");
                self.automation.add("dialog.tag.cancel", "button", "Cancel", &cancel);
                ok |= tag.clicked();
                close |= cancel.clicked();
            });
        });
        if close {
            self.tag_dialog = None;
            self.refocus();
            return;
        }
        if !ok {
            return;
        }
        let category = if draft.new_category.trim().is_empty() { draft.category.clone() } else { draft.new_category.trim().to_string() };
        let mut target = params(&[("index", json!(draft.index)), ("category", json!(category)), ("name", json!(draft.name))]);
        if let Some((start, end)) = draft.range {
            target.insert("start".into(), json!(start));
            target.insert("end".into(), json!(end));
        }
        match self.registry.run("tag.add", &mut self.session, &target) {
            Ok(_) => {
                let name = draft.name.trim().to_string();
                self.status = format!("Tagged as {category}: {name}.");
                self.last_tag_category = Some(category);
                self.tag_dialog = None;
                self.refocus();
            }
            Err(error) => {
                if let Some(draft) = &mut self.tag_dialog {
                    draft.error = Some(match error {
                        storyteller_engine::CommandError::Invalid { reason, .. } => sentence(&reason),
                        other => sentence(&other.to_string()),
                    });
                }
            }
        }
    }
}
