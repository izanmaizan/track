#![cfg(target_os = "macos")]

mod handwriting;
mod speech;

use std::{path::Path, process::Command, ptr::NonNull};

use block2::RcBlock;
use objc2::{AnyThread, MainThreadMarker, rc::Retained, runtime::AnyObject};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationOptions, NSApplicationActivationPolicy, NSEvent,
    NSEventMask, NSEventModifierFlags, NSEventType, NSPressureBehavior, NSPressureConfiguration,
    NSRunningApplication, NSStatusWindowLevel, NSTouchPhase, NSTouchTypeMask, NSView,
    NSWindowCollectionBehavior, NSWorkspace,
};
use objc2_core_graphics::{
    CGAssociateMouseAndMouseCursorPosition, CGEvent, CGPreflightListenEventAccess,
    CGRequestListenEventAccess,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

pub use handwriting::read_handwriting;
pub use speech::{Dictation, ask_to_listen, speech_languages};
pub use track_platform::*;

pub fn capabilities() -> Capabilities {
    let registry = Command::new("/usr/sbin/ioreg")
        .args(["-r", "-c", "AppleMultitouchDevice", "-d", "1"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let trackpad = registry.contains("AppleMultitouchDevice");
    Capabilities {
        trackpad,
        trackpad_aspect: aspect(&registry).unwrap_or(1.6),
        keys_in_other_apps: CGPreflightListenEventAccess(),
        pressure: registry.contains("\"ForceSupported\" = Yes"),
        touch_positions: trackpad,
        click_through: true,
        virtual_pen: false,
        speech: speech::available(),
        handwriting: true,
    }
}

fn aspect(registry: &str) -> Option<f32> {
    let number = |name: &str| {
        let (_, rest) = registry.split_once(&format!("\"{name}\" = "))?;
        rest.split(|c: char| !c.is_ascii_digit()).next()?.parse::<f32>().ok()
    };
    let aspect = number("Sensor Surface Width")? / number("Sensor Surface Height")?;
    (0.5..=4.0).contains(&aspect).then_some(aspect)
}

fn view(window: &impl HasWindowHandle) -> Option<Retained<NSView>> {
    MainThreadMarker::new()?;
    let RawWindowHandle::AppKit(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    unsafe { Retained::retain(handle.ns_view.as_ptr().cast::<NSView>()) }
}

pub fn show_problem(_text: &str) {}

pub fn enable_drawing_input(window: &impl HasWindowHandle) {
    let Some(view) = view(window) else { return };
    view.setAllowedTouchTypes(NSTouchTypeMask::Indirect);
    view.setWantsRestingTouches(true);
    let config = NSPressureConfiguration::initWithPressureBehavior(
        NSPressureConfiguration::alloc(),
        NSPressureBehavior::PrimaryGeneric,
    );
    view.setPressureConfiguration(Some(&config));
}

pub fn float_above_everything(window: &impl HasWindowHandle, layer: isize) {
    let Some(window) = view(window).and_then(|v| v.window()) else { return };
    window.setLevel(NSStatusWindowLevel + layer);
    window.setHasShadow(false);
    window.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::CanJoinAllApplications
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::IgnoresCycle,
    );
}

pub fn show_behind(window: &impl HasWindowHandle) {
    if let Some(window) = view(window).and_then(|v| v.window()) {
        window.orderBack(None);
    }
}

pub fn step_aside() {
    if let Some(main_thread) = MainThreadMarker::new() {
        NSApplication::sharedApplication(main_thread).hide(None);
    }
}

pub struct FrontApp(Retained<NSRunningApplication>);

impl FrontApp {
    pub fn current() -> Option<Self> {
        let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
        (app.processIdentifier() != std::process::id() as i32).then_some(Self(app))
    }

    pub fn activate(&self) {
        self.0.activateWithOptions(NSApplicationActivationOptions::empty());
    }
}

pub fn set_accessory(on: bool) {
    let Some(main_thread) = MainThreadMarker::new() else { return };
    NSApplication::sharedApplication(main_thread).setActivationPolicy(if on {
        NSApplicationActivationPolicy::Accessory
    } else {
        NSApplicationActivationPolicy::Regular
    });
}

pub fn cursor_position() -> Option<(f64, f64)> {
    let at = CGEvent::location(Some(&*CGEvent::new(None)?));
    Some((at.x, at.y))
}

pub fn freeze_cursor(frozen: bool) {
    CGAssociateMouseAndMouseCursorPosition(!frozen);
}

pub struct Monitor(Retained<AnyObject>);

pub fn request_key_access() {
    CGRequestListenEventAccess();
}

pub fn watch_keys(on_key: impl Fn(KeyFrame) + 'static) -> Option<Monitor> {
    const SPACE: u16 = 49;
    let handler = RcBlock::new(move |event: NonNull<NSEvent>| {
        let event = unsafe { event.as_ref() };
        if event.isARepeat() {
            return;
        }
        let modifiers = NSEventModifierFlags::Command
            | NSEventModifierFlags::Control
            | NSEventModifierFlags::Option
            | NSEventModifierFlags::Shift;
        let space = event.keyCode() == SPACE && !event.modifierFlags().intersects(modifiers);
        on_key(KeyFrame { space, down: event.r#type() == NSEventType::KeyDown });
    });
    let mask = NSEventMask::KeyDown | NSEventMask::KeyUp;
    NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &handler).map(Monitor)
}

pub fn watch_touches(on_frame: impl Fn(TouchFrame) + 'static) -> Option<Monitor> {
    let handler = RcBlock::new(move |event: NonNull<NSEvent>| {
        let touches =
            unsafe { event.as_ref() }.touchesMatchingPhase_inView(NSTouchPhase::Touching, None);
        let active: Vec<_> = touches.iter().filter(|t| !t.isResting()).collect();
        let finger = active.first().cloned().or_else(|| touches.anyObject());
        let pos = finger.map(|t| {
            let p = t.normalizedPosition();
            (p.x as f32, 1.0 - p.y as f32)
        });
        on_frame(TouchFrame { contacts: active.len().max(touches.count().min(1)), pos });
        event.as_ptr()
    });
    unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::Gesture, &handler) }
        .map(Monitor)
}

impl Drop for Monitor {
    fn drop(&mut self) {
        unsafe { NSEvent::removeMonitor(&self.0) }
    }
}

pub fn reveal_in_file_manager(path: &Path) -> std::io::Result<()> {
    Command::new("/usr/bin/open").arg("-R").arg(path).status().map(|_| ())
}
