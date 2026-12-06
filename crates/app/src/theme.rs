//! The app's look, as named tokens: the Method family's warm paper and ink neutrals (the same
//! values as Method Budget and Method Schedule), Storyteller's own rose accent, one type scale
//! and one spacing scale. docs/BRAND.md lists every token with its measured contrast; the test
//! at the bottom keeps those numbers honest. Pages are always white paper with black type.

use egui::{Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle, Theme};

/// One theme's colors. `LIGHT` and `DARK` are the two sets; `palette` picks one.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    /// The surface the pages sit on.
    pub desk: Color32,
    /// The top bar, the navigator, the find bar and the status bar.
    pub panel: Color32,
    /// Dialogs, Help windows, menus and popups.
    pub window: Color32,
    /// Text fields and other inset areas.
    pub field: Color32,
    /// Buttons at rest.
    pub control: Color32,
    /// Buttons under the pointer.
    pub control_hover: Color32,
    /// Text.
    pub ink: Color32,
    /// Labels and other running text in the interface; `ink` is kept for what stands out.
    pub ink_soft: Color32,
    /// Captions, hints, counts.
    pub muted: Color32,
    /// Dividers (decorative).
    pub rule: Color32,
    /// Borders that carry meaning: a focused field, a control's edge.
    pub rule_strong: Color32,
    /// Selection, focus, links, a chosen toggle, the mark.
    pub accent: Color32,
    /// The accent's text on `accent_soft`.
    pub accent_strong: Color32,
    /// Text on an accent fill.
    #[allow(dead_code, reason = "a family token; nothing in the app fills with the accent yet")]
    pub accent_ink: Color32,
    /// Selection and highlight fill.
    pub accent_soft: Color32,
    /// Amber: caution, notes that ask for care. Never an accent.
    pub note: Color32,
    /// Errors: a file that will not open, a failed save.
    pub error: Color32,
}

pub const LIGHT: Palette = Palette {
    desk: rgb(0xE8E5DD),
    panel: rgb(0xF7F6F2),
    window: rgb(0xFFFFFF),
    field: rgb(0xFFFFFF),
    control: rgb(0xEFEDE7),
    control_hover: rgb(0xE6E3DB),
    ink: rgb(0x1C2228),
    ink_soft: rgb(0x3A424C),
    muted: rgb(0x59626D),
    rule: rgb(0xDEDBD3),
    rule_strong: rgb(0x8F897C),
    accent: rgb(0xAE3D56),
    accent_strong: rgb(0x8C2F44),
    accent_ink: rgb(0xFFFFFF),
    accent_soft: rgb(0xF6E3E8),
    note: rgb(0x8A5A00),
    error: rgb(0xB3261E),
};

pub const DARK: Palette = Palette {
    desk: rgb(0x111417),
    panel: rgb(0x1B1F24),
    window: rgb(0x22272E),
    field: rgb(0x111417),
    control: rgb(0x2B3138),
    control_hover: rgb(0x353C45),
    ink: rgb(0xE4E8EC),
    ink_soft: rgb(0xC3CAD2),
    muted: rgb(0x9AA3AD),
    rule: rgb(0x2B3138),
    rule_strong: rgb(0x67717D),
    accent: rgb(0xEE8DA2),
    accent_strong: rgb(0xF6B8C6),
    accent_ink: rgb(0x2A0E16),
    accent_soft: rgb(0x47222D),
    note: rgb(0xE3B341),
    error: rgb(0xFF9C9C),
};

/// The palette for a theme.
pub fn palette(dark: bool) -> &'static Palette {
    if dark { &DARK } else { &LIGHT }
}

/// The page, in both themes: white paper, as a printed script is.
pub const PAGE: Color32 = Color32::WHITE;
/// Type on the page.
pub const PAGE_INK: Color32 = rgb(0x1A1A1A);
/// Page and scene numbers in the margins, and an empty line's element name.
pub const PAGE_MUTED: Color32 = rgb(0x707070);
/// The dashed rule where one page ends in the draft view (decorative).
pub const PAGE_RULE: Color32 = rgb(0xC4C4C4);
/// A find match on the page: the accent as a light wash.
pub const FIND_MARK: Color32 = rgb(0xEBBCC8);
/// A misspelled word on the page: a thin red underline (the page is always white paper).
pub const SPELL_MARK: Color32 = rgb(0xC0392B);
/// Selected text on the page: a lighter wash, so a find match inside it still shows.
pub const PAGE_SELECTION: Color32 = rgb(0xF5D9E0);
/// Revised text and its margin mark, for a set with no colour of its own (or one too light to
/// read): a deep blue that reads on white and on every page colour of the standard order.
pub const REVISED_INK: Color32 = rgb(0x173B7A);

/// Faint text on a coloured revised page, where [`PAGE_MUTED`] is too light to read.
pub const PAGE_MUTED_DEEP: Color32 = rgb(0x454545);

/// Faint text on `paper`.
pub fn muted_on(paper: Color32) -> Color32 {
    if paper == PAGE { PAGE_MUTED } else { PAGE_MUTED_DEEP }
}

/// A `#RRGGBB` colour, as revision sets keep them.
pub fn hex(text: &str) -> Option<Color32> {
    let digits = text.strip_prefix('#').filter(|d| d.len() == 6)?;
    u32::from_str_radix(digits, 16).ok().map(rgb)
}

/// The ink of a revision set's text and mark on `paper`: the set's own colour where it reads
/// there (4.5:1), else [`REVISED_INK`].
pub fn revised_ink(colour: Option<&str>, paper: Color32) -> Color32 {
    colour.and_then(hex).filter(|&ink| contrast(ink, paper) >= 4.5).unwrap_or(REVISED_INK)
}

/// The underline under words tagged for the breakdown: the category's colour, part see-through
/// so it marks the words without competing with them. A category with no colour gets a grey.
pub fn tag_ink(colour: Option<&str>) -> Color32 {
    let ink = colour.and_then(hex).unwrap_or(Color32::from_rgb(128, 128, 128));
    Color32::from_rgba_unmultiplied(ink.r(), ink.g(), ink.b(), 190)
}

/// WCAG 2.x contrast ratio.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    fn channel(c: u8) -> f32 {
        let c = f32::from(c) / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    }
    fn luminance(c: Color32) -> f32 {
        0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
    }
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

// The type scale, in points. The interface uses the system's own faces; the script is
// Courier Prime at 12 pt, set by the editor.
/// Section labels, counts and fine print.
pub const TYPE_SMALL: f32 = 11.0;
/// Labels, buttons and lists.
pub const TYPE_BODY: f32 = 13.0;
/// The script's name in the top bar.
pub const TYPE_TITLE: f32 = 13.5;
/// Headings in dialogs and Help windows.
pub const TYPE_HEADING: f32 = 17.0;
/// Code and the changelog's plain text.
pub const TYPE_MONO: f32 = 12.0;

// The spacing scale, in points.
pub const SPACE_1: f32 = 4.0;
pub const SPACE_2: f32 = 8.0;
pub const SPACE_3: f32 = 12.0;
pub const SPACE_4: f32 = 16.0;

/// Height of the bar along the top of the window (the title bar on macOS).
pub const TOP_BAR_HEIGHT: f32 = 38.0;
/// Height of one scene in the navigator.
pub const NAV_ROW_HEIGHT: f32 = 24.0;
/// Corners: controls, menus and windows.
pub const RADIUS_CONTROL: u8 = 6;
pub const RADIUS_MENU: u8 = 8;
pub const RADIUS_WINDOW: u8 = 10;

/// How the page draws its text boxes, in both themes: white paper, the light accent for the
/// caret and the selection, no box around a field.
pub fn page_visuals() -> egui::Visuals {
    let mut visuals = egui::Visuals::light();
    visuals.selection.bg_fill = PAGE_SELECTION;
    visuals.selection.stroke = Stroke::new(1.0, LIGHT.accent_strong);
    visuals.text_cursor.stroke = Stroke::new(2.0, LIGHT.accent);
    visuals.hyperlink_color = LIGHT.accent;
    visuals
}

/// An empty state: a short title and one line saying what to do, centered in the space.
pub fn empty_state(ui: &mut egui::Ui, title: &str, body: &str) {
    ui.add_space(SPACE_4 * 2.0);
    ui.vertical_centered(|ui| {
        ui.set_max_width((ui.available_width() - 2.0 * SPACE_4).max(120.0));
        ui.label(egui::RichText::new(title).strong());
        ui.add_space(SPACE_1);
        ui.label(egui::RichText::new(body).color(ui.visuals().weak_text_color()));
    });
}

/// A window that opens in the middle of the app's window, as a dialog should.
pub fn centered<'a>(window: egui::Window<'a>, ctx: &egui::Context) -> egui::Window<'a> {
    window.pivot(egui::Align2::CENTER_CENTER).default_pos(ctx.content_rect().center())
}

/// The frame for a modal question: a window's fill, corners and margin.
pub fn modal_frame(style: &egui::Style) -> egui::Frame {
    egui::Frame::popup(style).inner_margin(SPACE_4).corner_radius(CornerRadius::same(RADIUS_WINDOW))
}

/// A colour Scene Properties offers: the value saved in the file, and how its stripe draws in
/// each theme. A stripe carries meaning, so it holds 3:1 against the panel it sits on; the file
/// keeps one value whichever theme the writer works in.
pub struct SceneColour {
    pub name: &'static str,
    pub file: &'static str,
    pub light: Color32,
    pub dark: Color32,
}

pub const SCENE_COLOURS: [SceneColour; 8] = [
    SceneColour { name: "Red", file: "#E06666", light: rgb(0xE06666), dark: rgb(0xE06666) },
    SceneColour { name: "Orange", file: "#F6B26B", light: rgb(0xB6834F), dark: rgb(0xF6B26B) },
    SceneColour { name: "Yellow", file: "#FFD966", light: rgb(0xA38A41), dark: rgb(0xFFD966) },
    SceneColour { name: "Green", file: "#93C47D", light: rgb(0x719660), dark: rgb(0x93C47D) },
    SceneColour { name: "Teal", file: "#76A5AF", light: rgb(0x6A949D), dark: rgb(0x76A5AF) },
    SceneColour { name: "Blue", file: "#6FA8DC", light: rgb(0x6092BF), dark: rgb(0x6FA8DC) },
    SceneColour { name: "Purple", file: "#8E7CC3", light: rgb(0x8E7CC3), dark: rgb(0x8E7CC3) },
    SceneColour { name: "Pink", file: "#C27BA0", light: rgb(0xBE789C), dark: rgb(0xC27BA0) },
];

/// How a scene colour draws in this theme. A colour from a file that is none of ours draws as it is.
pub fn scene_stripe(rgb_value: (u8, u8, u8), dark: bool) -> Color32 {
    let (r, g, b) = rgb_value;
    let wanted = format!("#{r:02X}{g:02X}{b:02X}");
    SCENE_COLOURS.iter().find(|c| c.file == wanted).map_or(Color32::from_rgb(r, g, b), |c| if dark { c.dark } else { c.light })
}

/// A text box with the border that finds it on a dialog (3:1 against the window in both themes).
/// While it has the keyboard the field draws its own, in the accent.
pub fn field(ui: &mut egui::Ui, edit: egui::TextEdit<'_>) -> egui::Response {
    let response = ui.add(edit);
    field_border(ui, &response);
    response
}

/// The border [`field`] draws, for a text box added some other way.
pub fn field_border(ui: &egui::Ui, response: &egui::Response) {
    if !response.has_focus() {
        let colour = if ui.visuals().dark_mode { DARK.rule_strong } else { LIGHT.rule_strong };
        ui.painter().rect_stroke(response.rect, ui.visuals().widgets.inactive.corner_radius, Stroke::new(1.0, colour), egui::StrokeKind::Inside);
    }
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Sets both themes' type, spacing, surfaces and accent from the tokens.
pub fn apply(ctx: &egui::Context) {
    for theme in [Theme::Light, Theme::Dark] {
        ctx.style_mut_of(theme, |style| {
            let p = palette(theme == Theme::Dark);
            style.text_styles = [
                (TextStyle::Small, FontId::new(TYPE_SMALL, FontFamily::Proportional)),
                (TextStyle::Body, FontId::new(TYPE_BODY, FontFamily::Proportional)),
                (TextStyle::Button, FontId::new(TYPE_BODY, FontFamily::Proportional)),
                (TextStyle::Heading, FontId::new(TYPE_HEADING, FontFamily::Proportional)),
                (TextStyle::Monospace, FontId::new(TYPE_MONO, FontFamily::Monospace)),
            ]
            .into();
            style.spacing.button_padding = egui::vec2(SPACE_2, 3.0);
            style.spacing.item_spacing = egui::vec2(SPACE_2, SPACE_1);
            style.spacing.window_margin = egui::Margin::same(SPACE_4 as i8);
            style.spacing.menu_margin = egui::Margin::same(SPACE_1 as i8 + 2);

            let visuals = &mut style.visuals;
            visuals.panel_fill = p.panel;
            visuals.window_fill = p.window;
            visuals.window_stroke = Stroke::new(1.0, p.rule);
            visuals.extreme_bg_color = p.desk;
            visuals.text_edit_bg_color = Some(p.field);
            visuals.faint_bg_color = p.control;
            visuals.code_bg_color = p.control;
            visuals.weak_text_color = Some(p.muted);
            visuals.warn_fg_color = p.note;
            visuals.error_fg_color = p.error;
            visuals.hyperlink_color = p.accent;
            visuals.selection.bg_fill = p.accent_soft;
            visuals.selection.stroke = Stroke::new(1.0, p.accent_strong);
            visuals.window_corner_radius = CornerRadius::same(RADIUS_WINDOW);
            visuals.menu_corner_radius = CornerRadius::same(RADIUS_MENU);

            let widgets = &mut visuals.widgets;
            widgets.noninteractive.bg_fill = p.panel;
            widgets.noninteractive.weak_bg_fill = p.panel;
            widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.rule);
            widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.ink_soft);
            for (widget, fill) in
                [(&mut widgets.inactive, p.control), (&mut widgets.hovered, p.control_hover), (&mut widgets.active, p.control_hover)]
            {
                widget.bg_fill = fill;
                widget.weak_bg_fill = fill;
                widget.fg_stroke = Stroke::new(1.0, p.ink);
            }
            widgets.inactive.bg_stroke = Stroke::NONE;
            widgets.hovered.bg_stroke = Stroke::new(1.0, p.rule_strong);
            widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
            widgets.open.bg_fill = p.control_hover;
            widgets.open.weak_bg_fill = p.control_hover;
            widgets.open.bg_stroke = Stroke::new(1.0, p.rule_strong);
            widgets.open.fg_stroke = Stroke::new(1.0, p.ink);
            for widget in [&mut widgets.noninteractive, &mut widgets.inactive, &mut widgets.hovered, &mut widgets.active, &mut widgets.open] {
                widget.corner_radius = CornerRadius::same(RADIUS_CONTROL);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every pair BRAND.md lists, with what it needs: 4.5 for text, 3 for meaningful borders.
    fn pairs(p: &Palette) -> Vec<(&'static str, Color32, Color32, f32)> {
        vec![
            ("ink on panel", p.ink, p.panel, 4.5),
            ("ink on window", p.ink, p.window, 4.5),
            ("ink on control", p.ink, p.control, 4.5),
            ("ink on control-hover", p.ink, p.control_hover, 4.5),
            ("ink on accent-soft", p.ink, p.accent_soft, 4.5),
            ("ink-soft on panel", p.ink_soft, p.panel, 4.5),
            ("muted on panel", p.muted, p.panel, 4.5),
            ("muted on window", p.muted, p.window, 4.5),
            ("muted on desk", p.muted, p.desk, 4.5),
            ("muted on accent-soft", p.muted, p.accent_soft, 4.5),
            ("accent on panel", p.accent, p.panel, 4.5),
            ("accent on window", p.accent, p.window, 4.5),
            ("accent on desk", p.accent, p.desk, 4.5),
            ("accent-strong on accent-soft", p.accent_strong, p.accent_soft, 4.5),
            ("accent-ink on accent", p.accent_ink, p.accent, 4.5),
            ("note on window", p.note, p.window, 4.5),
            ("error on window", p.error, p.window, 4.5),
            ("error on panel", p.error, p.panel, 4.5),
            ("rule-strong on panel", p.rule_strong, p.panel, 3.0),
            ("rule-strong on window", p.rule_strong, p.window, 3.0),
        ]
    }

    #[test]
    fn scene_colours_hold_three_to_one_on_the_panel() {
        for colour in &SCENE_COLOURS {
            let (light, dark) = (contrast(colour.light, LIGHT.panel), contrast(colour.dark, DARK.panel));
            assert!(light >= 3.0, "{} in light: {light:.2}", colour.name);
            assert!(dark >= 3.0, "{} in dark: {dark:.2}", colour.name);
        }
        // Drawn by theme from the value in the file; an unknown colour as it came.
        assert_eq!(scene_stripe((0xFF, 0xD9, 0x66), false), SCENE_COLOURS[2].light);
        assert_eq!(scene_stripe((0xFF, 0xD9, 0x66), true), SCENE_COLOURS[2].dark);
        assert_eq!(scene_stripe((1, 2, 3), false), Color32::from_rgb(1, 2, 3));
    }

    #[test]
    fn every_pair_meets_wcag_aa() {
        let mut failures = Vec::new();
        for (name, palette) in [("light", &LIGHT), ("dark", &DARK)] {
            for (pair, fg, bg, needs) in pairs(palette) {
                let ratio = contrast(fg, bg);
                if ratio < needs {
                    failures.push(format!("{pair} ({name}): {ratio:.2}, needs {needs}"));
                }
            }
        }
        for (pair, fg, bg) in [
            ("page ink on page", PAGE_INK, PAGE),
            ("page muted on page", PAGE_MUTED, PAGE),
            ("page ink on find mark", PAGE_INK, FIND_MARK),
            ("page ink on selection", PAGE_INK, PAGE_SELECTION),
            ("accent on page", LIGHT.accent, PAGE),
            ("selected text on selection", LIGHT.accent_strong, PAGE_SELECTION),
        ] {
            let ratio = contrast(fg, bg);
            if ratio < 4.5 {
                failures.push(format!("{pair}: {ratio:.2}, needs 4.5"));
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
    }

    /// Type, revised text and the margin numbers read on every page colour of the standard
    /// order, as they do on white.
    #[test]
    fn page_colours_keep_the_page_readable() {
        let mut failures = Vec::new();
        let papers = storyteller_core::model::REVISION_COLORS.iter().map(|(name, page)| (*name, page.and_then(hex).unwrap_or(PAGE)));
        for (name, paper) in papers {
            for (pair, ink) in [("page ink", PAGE_INK), ("revised ink", REVISED_INK), ("page muted", muted_on(paper))] {
                let ratio = contrast(ink, paper);
                if ratio < 4.5 {
                    failures.push(format!("{pair} on {name}: {ratio:.2}, needs 4.5"));
                }
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
        // A set's own colour is used only where it reads.
        assert_eq!(revised_ink(Some("#C00000"), PAGE), rgb(0xC00000));
        assert_eq!(revised_ink(Some("#FFFF00"), PAGE), REVISED_INK);
        assert_eq!(revised_ink(Some("blue"), PAGE), REVISED_INK);
        assert_eq!(revised_ink(None, PAGE), REVISED_INK);
    }

    /// Prints the table BRAND.md carries: `cargo test -p method-storyteller contrast_table -- --nocapture`.
    #[test]
    fn contrast_table() {
        for ((pair, fg, bg, needs), (_, dfg, dbg, _)) in pairs(&LIGHT).into_iter().zip(pairs(&DARK)) {
            println!("| {pair} | {:.2} | {:.2} | {needs} |", contrast(fg, bg), contrast(dfg, dbg));
        }
        for (pair, fg, bg) in [
            ("page ink on page", PAGE_INK, PAGE),
            ("page muted on page", PAGE_MUTED, PAGE),
            ("page ink on find mark", PAGE_INK, FIND_MARK),
            ("page ink on selection", PAGE_INK, PAGE_SELECTION),
            ("accent on page", LIGHT.accent, PAGE),
            ("selected text on selection", LIGHT.accent_strong, PAGE_SELECTION),
        ] {
            println!("| {pair} | {:.2} | {:.2} | 4.5 |", contrast(fg, bg), contrast(fg, bg));
        }
    }
}
