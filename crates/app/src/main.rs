//! Method Storyteller desktop app.
//!
//! `method-storyteller-app [script.osf|script.fountain|script.fdx] [--control <port>]
//! [--open-sample] [--check-for-updates]`

mod app;
mod automation;
mod editor;
mod file_window;
mod help;
mod messages;
#[cfg(target_os = "macos")]
mod native_menu;
mod prefs;
mod recent;
mod recovery;
mod text_field;
mod theme;
mod updates;

use std::path::PathBuf;

fn main() -> eframe::Result {
    let mut control_port = None;
    let mut file = None;
    let mut flags = app::StartFlags::default();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--control" => control_port = args.next().and_then(|p| p.parse::<u16>().ok()),
            // Method Launcher's requests (SUITE-STANDARDS.md §3).
            "--open-sample" => flags.open_sample = true,
            "--check-for-updates" => flags.check_for_updates = true,
            "-V" | "--version" => {
                println!("{}", storyteller_engine::version_line());
                return Ok(());
            }
            other => file = Some(PathBuf::from(other)),
        }
    }

    // Last-resort guard: frame code also runs under `catch_unwind` (see `app.rs`), so a bug
    // shows an error instead of losing the script. The hook only reports.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        eprintln!("Method Storyteller hit an internal error. A recovery copy of the script is kept; please report this.");
        default_hook(info);
    }));

    prefs::migrate_legacy_folders();
    updates::sweep_at_startup();

    let viewport = egui::ViewportBuilder::default()
        .with_title(storyteller_engine::APP_NAME)
        .with_icon(window_icon(cfg!(target_os = "macos")))
        .with_inner_size([1180.0, 900.0])
        .with_min_inner_size([640.0, 480.0]);
    // macOS: one unified bar. The window's content runs under a transparent title bar, and the
    // app draws its title and controls there beside the traffic lights.
    #[cfg(target_os = "macos")]
    let viewport = viewport.with_fullsize_content_view(true).with_titlebar_shown(false).with_title_shown(false);
    // Files opened from the Finder arrive as an Apple Event while the app launches (macOS).
    storyteller_platform::install();
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        storyteller_engine::APP_NAME,
        options,
        Box::new(move |cc| Ok(Box::new(app::StorytellerApp::new(cc, file, control_port, flags)))),
    )
}

/// The icon eframe gives the app at launch. With none set, eframe puts its own over ours. On
/// macOS an empty one makes it leave the Dock icon alone, so the bundle's `AppIcon.icns` shows;
/// elsewhere the window gets the app's icon.
fn window_icon(macos: bool) -> egui::IconData {
    if macos {
        return egui::IconData::default();
    }
    eframe::icon_data::from_png_bytes(include_bytes!("../../../packaging/icons/icon-256.png")).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::window_icon;

    #[test]
    fn the_icon_is_the_bundles_on_macos_and_ours_elsewhere() {
        assert_eq!(window_icon(true), egui::IconData::default(), "eframe leaves the Dock icon alone only for an empty one");
        let icon = window_icon(false);
        assert_eq!((icon.width, icon.height), (256, 256));
        assert!(icon.rgba.iter().any(|&b| b != 0));
    }
}
