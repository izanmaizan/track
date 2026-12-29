#![cfg(target_os = "windows")]

use std::{os::windows::process::CommandExt, path::Path, process::Command};

use raw_window_handle::HasWindowHandle;
pub use track_platform::*;

pub fn capabilities() -> Capabilities {
    Capabilities { trackpad_aspect: 1.6, click_through: true, ..Capabilities::default() }
}

pub fn enable_drawing_input(_window: &impl HasWindowHandle) {}

pub fn float_above_everything(_window: &impl HasWindowHandle, _layer: isize) {}

pub fn show_behind(_window: &impl HasWindowHandle) {}

pub fn step_aside() {}

pub struct FrontApp(());

impl FrontApp {
    pub fn current() -> Option<Self> {
        None
    }

    pub fn activate(&self) {}
}

pub fn set_accessory(_on: bool) {}

pub fn cursor_position() -> Option<(f64, f64)> {
    None
}

pub fn freeze_cursor(_frozen: bool) {}

pub struct Monitor(());

pub fn request_key_access() {}

pub fn watch_keys(_on_key: impl Fn(KeyFrame) + 'static) -> Option<Monitor> {
    None
}

pub fn watch_touches(_on_frame: impl Fn(TouchFrame) + 'static) -> Option<Monitor> {
    None
}

pub fn reveal_in_file_manager(path: &Path) -> std::io::Result<()> {
    Command::new("explorer").raw_arg(format!("/select,\"{}\"", path.display())).spawn().map(|_| ())
}
