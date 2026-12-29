#![cfg(target_os = "windows")]

use std::{
    ffi::c_void, os::windows::process::CommandExt, path::Path, process::Command, ptr::null_mut,
};

use raw_window_handle::HasWindowHandle;
pub use track_platform::*;

pub fn capabilities() -> Capabilities {
    Capabilities { trackpad_aspect: 1.6, click_through: true, ..Capabilities::default() }
}

#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(owner: *mut c_void, text: *const u16, title: *const u16, kind: u32) -> i32;
}

pub fn show_problem(text: &str) {
    const ERROR_ICON: u32 = 0x10;
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide("TRACK"));
    unsafe { MessageBoxW(null_mut(), text.as_ptr(), title.as_ptr(), ERROR_ICON) };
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

pub fn speech_languages() -> Vec<(String, String)> {
    Vec::new()
}

pub fn ask_to_listen(on_answer: impl Fn(bool) + Send + 'static) {
    on_answer(false);
}

pub fn read_handwriting(_png: &[u8]) -> Result<Vec<Reading>, String> {
    Ok(Vec::new())
}

pub struct Dictation(());

impl Dictation {
    pub fn start(
        _language: Option<&str>,
        _online: bool,
        _on_speech: impl Fn(Speech) + Send + 'static,
    ) -> Result<Self, String> {
        Err("Voice is not available on this system yet.".into())
    }
}
