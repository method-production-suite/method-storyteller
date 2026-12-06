//! View > Writing Goal…: a target for this sitting, in words or pages, with progress in the
//! status bar. The target is kept in the app's settings; progress counts from when the goal was
//! set, or from when the script was opened, and never goes below nothing. Nothing goes into the
//! script.

use super::*;
use crate::prefs::{GoalUnit, WritingGoal};

/// The dialog's draft.
pub(super) struct GoalDraft {
    amount: String,
    unit: GoalUnit,
    error: Option<String>,
    focused: bool,
}

/// The words a writer counts: the text of every printed element, without its markup. Outline
/// paragraphs (sections and synopses) and notes are not counted.
pub(super) fn words(script: &storyteller_core::Script) -> u32 {
    let count: usize = script
        .elements
        .iter()
        .filter(|e| !matches!(e.kind, ElementKind::Section | ElementKind::Synopsis | ElementKind::PageBreak))
        .map(|e| storyteller_core::inline::plain(&e.text).split_whitespace().count())
        .sum();
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// How far the writer is: written so far, and the target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Progress {
    pub done: u32,
    pub target: u32,
    pub unit: GoalUnit,
}

impl Progress {
    /// The status bar's line: `Goal: 412 of 1,000 words`, then `Goal reached: …`.
    pub fn line(&self) -> String {
        let unit = match (self.unit, self.target) {
            (GoalUnit::Words, 1) => "word",
            (GoalUnit::Words, _) => "words",
            (GoalUnit::Pages, 1) => "page",
            (GoalUnit::Pages, _) => "pages",
        };
        let lead = if self.done >= self.target { "Goal reached" } else { "Goal" };
        format!("{lead}: {} of {} {unit}", thousands(self.done), thousands(self.target))
    }
}

fn thousands(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

impl StorytellerApp {
    /// The count the goal is measured in, now.
    fn goal_count(&mut self, unit: GoalUnit) -> u32 {
        match unit {
            GoalUnit::Pages => u32::try_from(self.session.shown_pages().page_count()).unwrap_or(u32::MAX),
            GoalUnit::Words => {
                let edits = self.session.edits();
                match self.goal_words {
                    Some((seen, words)) if seen == edits => words,
                    _ => {
                        let count = words(&self.session.script);
                        self.goal_words = Some((edits, count));
                        count
                    }
                }
            }
        }
    }

    /// The goal's progress, or `None` when no goal is set. The starting count is taken the first
    /// time it is asked for after the goal is set or a script is opened.
    pub(super) fn goal_progress(&mut self) -> Option<Progress> {
        let goal = self.prefs.get().general.writing_goal;
        if goal.amount == 0 {
            return None;
        }
        let now = self.goal_count(goal.unit);
        let start = *self.goal_start.get_or_insert(now);
        Some(Progress { done: now.saturating_sub(start), target: goal.amount, unit: goal.unit })
    }

    /// View > Writing Goal…: opens the dialog with the current goal.
    pub(super) fn open_goal_dialog(&mut self) {
        let goal = self.prefs.get().general.writing_goal;
        let amount = if goal.amount == 0 { String::new() } else { goal.amount.to_string() };
        self.goal_dialog = Some(GoalDraft { amount, unit: goal.unit, error: None, focused: false });
    }

    pub(super) fn goal_dialog(&mut self, ctx: &egui::Context) {
        let Some(draft) = &mut self.goal_dialog else { return };
        let (mut set, mut clear) = (false, false);
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        egui::Window::new("Writing Goal").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_TOP, [0.0, 120.0]).show(ctx, |ui| {
            ui.label("Write this much in this sitting:");
            ui.horizontal(|ui| {
                let response = theme::field(ui, egui::TextEdit::singleline(&mut draft.amount).hint_text("1000").desired_width(80.0));
                self.automation.add("dialog.goal.amount", "textbox", "Goal", &response);
                if !draft.focused {
                    response.request_focus();
                    draft.focused = true;
                }
                set |= response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let words = ui.radio_value(&mut draft.unit, GoalUnit::Words, "words");
                self.automation.add("dialog.goal.words", "radio", "words", &words);
                let pages = ui.radio_value(&mut draft.unit, GoalUnit::Pages, "pages");
                self.automation.add("dialog.goal.pages", "radio", "pages", &pages);
            });
            ui.label(egui::RichText::new("Progress shows in the status bar, counted from now.").weak());
            if let Some(error) = &draft.error {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
            ui.add_space(theme::SPACE_2);
            ui.horizontal(|ui| {
                let ok = ui.button("Set Goal");
                self.automation.add("dialog.goal.ok", "button", "Set Goal", &ok);
                let remove = ui.button("No Goal");
                self.automation.add("dialog.goal.clear", "button", "No Goal", &remove);
                let cancel = ui.button("Cancel");
                self.automation.add("dialog.goal.cancel", "button", "Cancel", &cancel);
                set |= ok.clicked();
                clear |= remove.clicked();
                close |= cancel.clicked();
            });
        });
        if clear {
            self.prefs.update(|p| p.general.writing_goal = WritingGoal::default());
            self.status = "No writing goal.".into();
            close = true;
        } else if set {
            match draft.amount.trim().replace(',', "").parse::<u32>() {
                Ok(amount) if amount > 0 && amount <= 1_000_000 => {
                    let unit = draft.unit;
                    self.prefs.update(|p| p.general.writing_goal = WritingGoal { amount, unit });
                    self.goal_start = None;
                    self.status = Progress { done: 0, target: amount, unit }.line();
                    close = true;
                }
                _ => draft.error = Some("Type a number, such as 1000.".into()),
            }
        }
        if close {
            self.goal_dialog = None;
            self.refocus();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_reads_naturally() {
        let line = |done, target, unit| Progress { done, target, unit }.line();
        assert_eq!(line(412, 1000, GoalUnit::Words), "Goal: 412 of 1,000 words");
        assert_eq!(line(1032, 1000, GoalUnit::Words), "Goal reached: 1,032 of 1,000 words");
        assert_eq!(line(0, 1, GoalUnit::Pages), "Goal: 0 of 1 page");
        assert_eq!(line(3, 2, GoalUnit::Pages), "Goal reached: 3 of 2 pages");
        assert_eq!(thousands(1_234_567), "1,234,567");
    }

    #[test]
    fn words_count_what_prints() {
        let script = storyteller_core::fountain::parse(
            "# Act One\n\n= A synopsis here.\n\nINT. HUT - DAY\n\nThe **lamp** swings. [[a note]]\n\nNORA\nIt held.\n",
        )
        .unwrap();
        // INT. HUT - DAY (4), The lamp swings. (3), NORA (1), It held. (2); not the section,
        // the synopsis or the note.
        assert_eq!(words(&script), 10);
    }
}
