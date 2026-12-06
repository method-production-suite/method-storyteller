//! The system's Open and Save windows, shown without blocking the app.
//!
//! A blocking window inside a frame is not safe on macOS: the system can run the app's event
//! loop again under it, and winit aborts rather than handle an event inside another. So the
//! window is started after the frame, as a sheet on macOS, and its answer comes back over a
//! channel for a later frame to act on.

use std::path::PathBuf;
use std::sync::mpsc::Sender;

/// What to ask for.
pub enum Ask {
    Open(rfd::AsyncFileDialog),
    Save(rfd::AsyncFileDialog),
}

/// Shows the window and returns at once. The answer, or `None` for Cancel, goes to `answer`, and
/// `ctx` draws a frame to read it.
#[cfg_attr(test, allow(dead_code))] // Tests answer for the window, and show none.
pub fn show(ask: Ask, answer: Sender<Option<PathBuf>>, ctx: egui::Context) {
    // macOS starts a window only on its main thread; the main queue runs this once winit has
    // finished with the frame.
    #[cfg(target_os = "macos")]
    dispatch2::DispatchQueue::main().exec_async(move || match ask {
        Ask::Open(dialog) => wait(dialog.pick_file(), answer, ctx),
        Ask::Save(dialog) => wait(dialog.save_file(), answer, ctx),
    });
    #[cfg(not(target_os = "macos"))]
    match ask {
        Ask::Open(dialog) => wait(dialog.pick_file(), answer, ctx),
        Ask::Save(dialog) => wait(dialog.save_file(), answer, ctx),
    }
}

/// Waits for the window on a thread of its own. If the thread cannot start, `answer` is dropped,
/// which the app reads as Cancel.
#[cfg_attr(test, allow(dead_code))]
fn wait(window: impl Future<Output = Option<rfd::FileHandle>> + Send + 'static, answer: Sender<Option<PathBuf>>, ctx: egui::Context) {
    let repaint = ctx.clone();
    let started = std::thread::Builder::new().name("file window".into()).spawn(move || {
        let _ = answer.send(pollster::block_on(window).map(|file| file.path().to_path_buf()));
        drop(answer);
        ctx.request_repaint();
    });
    if started.is_err() {
        repaint.request_repaint();
    }
}
