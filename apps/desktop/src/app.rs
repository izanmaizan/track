use std::{
    path::PathBuf,
    sync::Arc,
    thread::JoinHandle,
    time::{Duration, Instant},
};

use crate::platform::{
    self, Capabilities, Dictation, FrontApp, KeyFrame, Monitor, Speech, TouchFrame,
};
use anyhow::{Context as _, Result};
use egui_winit::winit::{
    application::ApplicationHandler,
    dpi::{LogicalPosition, LogicalSize},
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy},
    keyboard::{KeyCode, PhysicalKey},
    monitor::MonitorHandle,
    window::{Window, WindowId, WindowLevel},
};
use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey},
};
use track_core::{
    Bounds, Document, DoublePress, DoublePressDetector, InputSource, Item, Point, PointerSample,
    TouchTracker,
};

use crate::{
    area,
    ask::{self, Ask, Job},
    bridge::{Action, Bridge, Drawing, Request, Target},
    files::{self, Files, Format},
    host::{Gpu, Host},
    search::{self, Note, Search},
    settings::{Hotkeys, Settings, Theme},
    surface::Surface,
    ui::{self, Command, Status},
};

const MESSAGE_TIME: Duration = Duration::from_secs(6);
const SAVE_DELAY: Duration = Duration::from_secs(2);
const DISPLAY_CHECK: Duration = Duration::from_secs(2);

pub enum AppEvent {
    Hotkey(GlobalHotKeyEvent),
    Touch(TouchFrame),
    Key(KeyFrame),
    Exported(Result<PathBuf>),
    Assistant(Request),
    MayListen(bool),
    Speech(Speech),
    Answered(u32, String),
    Read(u64, Result<Vec<Note>>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Off,
    Drawing,
    ChoosingArea,
    Interacting,
}

struct Overlay {
    host: Host,
    surface: Surface,
    display: Display,
}

#[derive(Clone, PartialEq)]
struct Display {
    name: String,
    position: LogicalPosition<i32>,
    size: LogicalSize<i32>,
}

impl Display {
    fn new(monitor: &MonitorHandle) -> Self {
        Self {
            name: monitor.name().unwrap_or_else(|| "Display".into()),
            position: monitor.position().to_logical(monitor.scale_factor()),
            size: monitor.size().to_logical(monitor.scale_factor()),
        }
    }

    fn contains(&self, p: LogicalPosition<i32>) -> bool {
        (self.position.x..self.position.x + self.size.width).contains(&p.x)
            && (self.position.y..self.position.y + self.size.height).contains(&p.y)
    }
}

struct Canvas {
    host: Host,
    surface: Surface,
    settings_open: bool,
    search: Option<Search>,
}

struct Shortcuts {
    manager: GlobalHotKeyManager,
    escape: Option<HotKey>,
    trackpad: Option<HotKey>,
    annotate: Option<HotKey>,
    interact: Option<HotKey>,
    canvas: Option<HotKey>,
}

pub struct App {
    proxy: EventLoopProxy<AppEvent>,
    files: Files,
    settings: Settings,
    saved_settings: Settings,
    capabilities: Capabilities,
    gpu: Option<Gpu>,
    canvas: Option<Canvas>,
    canvas_open: bool,
    overlays: Vec<Overlay>,
    toolbar: Option<Host>,
    mode: Mode,
    return_to: Option<FrontApp>,
    active: usize,
    shortcuts: Option<Shortcuts>,
    touch_monitor: Option<Monitor>,
    key_monitor: Option<Monitor>,
    space: DoublePressDetector,
    toolbar_shown: bool,
    touch: TouchTracker,
    cursor_frozen: bool,
    pressure: Option<f32>,
    message: Option<(String, Option<PathBuf>)>,
    message_until: Option<Instant>,
    save_at: Option<Instant>,
    saver: Option<JoinHandle<()>>,
    check_displays_at: Instant,
    bridge: Option<Bridge>,
    dictation: Option<Dictation>,
    languages: Vec<(String, String)>,
    asking_permission: bool,
    ask: Option<Ask>,
    seen: Vec<Arc<Item>>,
    searches: u64,
}

impl App {
    pub fn new(proxy: EventLoopProxy<AppEvent>) -> Result<Self> {
        let files = Files::new()?;
        let settings = files.load_settings();
        Ok(Self {
            proxy,
            files,
            saved_settings: settings.clone(),
            settings,
            capabilities: platform::capabilities(),
            gpu: None,
            canvas: None,
            canvas_open: false,
            overlays: Vec::new(),
            toolbar: None,
            mode: Mode::Off,
            return_to: None,
            active: 0,
            shortcuts: None,
            touch_monitor: None,
            key_monitor: None,
            space: DoublePressDetector::default(),
            toolbar_shown: false,
            touch: TouchTracker::default(),
            cursor_frozen: false,
            pressure: None,
            message: None,
            message_until: None,
            save_at: None,
            saver: None,
            check_displays_at: Instant::now(),
            bridge: None,
            dictation: None,
            languages: platform::speech_languages(),
            asking_permission: false,
            ask: None,
            seen: Vec::new(),
            searches: 0,
        })
    }

    fn start(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        let gpu = Gpu::new(event_loop)?;
        let attributes = Window::default_attributes()
            .with_title("TRACK")
            .with_inner_size(LogicalSize::new(1100.0, 740.0))
            .with_min_inner_size(LogicalSize::new(760.0, 560.0));
        let host = Host::new(event_loop, &gpu, attributes)?;
        platform::enable_drawing_input(&host.window);
        let mut surface = Surface::default();
        surface.doc = Document::from(self.files.load_canvas());
        self.canvas = Some(Canvas { host, surface, settings_open: false, search: None });
        self.gpu = Some(gpu);

        let proxy = self.proxy.clone();
        GlobalHotKeyEvent::set_event_handler(Some(move |event| {
            let _ = proxy.send_event(AppEvent::Hotkey(event));
        }));
        self.apply_hotkeys();
        let proxy = self.proxy.clone();
        self.touch_monitor = platform::watch_touches(move |frame| {
            let _ = proxy.send_event(AppEvent::Touch(frame));
        });
        self.capabilities.touch_positions &= self.touch_monitor.is_some();
        let proxy = self.proxy.clone();
        self.key_monitor = platform::watch_keys(move |key| {
            let _ = proxy.send_event(AppEvent::Key(key));
        });

        self.sync_bridge();
        self.paint_canvas(event_loop);
        self.on_double_press(event_loop, DoublePress::Quick);
        Ok(())
    }

    fn sync_bridge(&mut self) {
        if !self.settings.assistants {
            self.bridge = None;
        } else if self.bridge.is_none() {
            match Bridge::open(self.files.assistant.clone(), self.proxy.clone()) {
                Ok(bridge) => self.bridge = Some(bridge),
                Err(error) => {
                    self.settings.assistants = false;
                    self.say(format!("AI assistants cannot connect: {error:#}"), None);
                }
            }
        }
    }

    fn assist(
        &mut self,
        event_loop: &ActiveEventLoop,
        action: Action,
        on: Option<Target>,
    ) -> Result<Drawing> {
        if on == Some(Target::Screen) && self.mode == Mode::Off {
            self.try_mode(event_loop, Mode::Interacting);
        }
        let canvas = on.map_or(self.mode == Mode::Off, |on| on == Target::Canvas);
        let surface = if canvas {
            self.canvas.as_mut().map(|c| &mut c.surface)
        } else {
            self.overlays.get_mut(self.active).map(|o| &mut o.surface)
        };
        let surface = surface.context("TRACK could not open that surface")?;
        let (said, changed) = match action {
            Action::Look => {
                self.seen = surface.doc.items().to_vec();
                ("An AI assistant looked at the drawing".into(), false)
            }
            Action::Draw { items, remove } => {
                let count = items.len();
                let there =
                    |old: &Arc<Item>| surface.doc.items().iter().any(|i| Arc::ptr_eq(i, old));
                let old =
                    remove.iter().map(|&i| self.seen.get(i).filter(|old| there(old)).cloned());
                let old = old.collect::<Option<Vec<_>>>();
                surface.insert(
                    items,
                    &old.context("an item to remove is not there, call get_drawing again")?,
                );
                let things = if count == 1 { "item" } else { "items" };
                let place = if canvas { "canvas" } else { "screen" };
                (format!("An AI assistant drew {count} {things} on the {place}"), true)
            }
            Action::Undo => {
                surface.edit(Document::undo);
                ("An AI assistant used undo".into(), true)
            }
            Action::Clear => {
                surface.edit(Document::clear);
                ("An AI assistant cleared the drawing. Undo brings it back".into(), true)
            }
        };
        let drawing = Drawing {
            surface: if canvas { "canvas" } else { "screen" },
            visible: surface.visible().context("the surface has no size yet")?,
            items: surface.doc.items().to_vec(),
        };
        if canvas && changed {
            self.save_at = Some(Instant::now() + SAVE_DELAY);
            if self.mode == Mode::Off && !self.canvas_open {
                self.show_canvas();
            }
        }
        self.say(said, None);
        Ok(drawing)
    }

    fn start_dictation(&mut self) {
        let proxy = self.proxy.clone();
        let language = self.settings.voice_language.as_deref();
        let started = Dictation::start(language, self.settings.voice_online, move |speech| {
            let _ = proxy.send_event(AppEvent::Speech(speech));
        });
        match started {
            Ok(dictation) => {
                let settings = self.settings.clone();
                self.edit(|s| {
                    s.finish();
                    s.commit_text(&settings);
                });
                self.dictation = Some(dictation);
                self.say("Listening. Press M or Esc to finish.", None);
            }
            Err(error) => self.voice_problem(error),
        }
    }

    fn voice_problem(&mut self, text: impl Into<String>) {
        match &mut self.ask {
            Some(ask) => ask.error = Some(text.into()),
            None => self.say(text, None),
        }
        self.redraw_all();
    }

    fn stop_dictation(&mut self) {
        if self.dictation.take().is_some() {
            let settings = self.settings.clone();
            self.edit(|s| s.commit_text(&settings));
            self.message = None;
            self.redraw_all();
        }
    }

    fn on_speech(&mut self, speech: Speech) {
        if self.dictation.is_none() {
            return;
        }
        match speech {
            Speech::Heard(text) => {
                if let Some(ask) = &mut self.ask {
                    ask.hear(&text);
                } else {
                    let settings = self.settings.clone();
                    self.edit(|s| s.dictate(&text, &settings));
                }
                self.redraw_all();
            }
            Speech::Finished => self.stop_dictation(),
            Speech::Failed(error) => {
                self.stop_dictation();
                self.voice_problem(format!("Voice stopped: {error}"));
            }
        }
    }

    fn say(&mut self, text: impl Into<String>, file: Option<PathBuf>) {
        let text = text.into();
        tracing::info!("{text}");
        self.show_message(text, file);
    }

    fn show_message(&mut self, text: String, file: Option<PathBuf>) {
        self.message = Some((text, file));
        self.message_until = Some(Instant::now() + MESSAGE_TIME);
        self.redraw_all();
    }

    fn redraw_all(&self) {
        let overlays = self.overlays.iter().map(|o| &o.host);
        for host in self.canvas.iter().map(|c| &c.host).chain(overlays).chain(&self.toolbar) {
            host.window.request_redraw();
        }
    }

    fn apply_hotkeys(&mut self) {
        if let Some(old) = self.shortcuts.take() {
            for key in [old.trackpad, old.annotate, old.interact, old.canvas].into_iter().flatten()
            {
                if let Err(error) = old.manager.unregister(key) {
                    tracing::warn!("could not release {key}: {error}");
                }
            }
        }
        let manager = match GlobalHotKeyManager::new() {
            Ok(manager) => manager,
            Err(error) => return self.say(format!("Global shortcuts are off: {error}"), None),
        };
        let mut problems = Vec::new();
        let mut register = |text: &str| {
            let key = text.parse::<HotKey>().map_err(|e| e.to_string());
            match key.and_then(|k| manager.register(k).map(|()| k).map_err(|e| e.to_string())) {
                Ok(key) => Some(key),
                Err(error) => {
                    problems.push(format!("{text}: {error}"));
                    None
                }
            }
        };
        let Hotkeys { trackpad, annotate, interact, canvas } = self.settings.hotkeys.clone();
        let trackpad = register(&trackpad);
        let (annotate, interact, canvas) =
            (register(&annotate), register(&interact), register(&canvas));
        self.shortcuts =
            Some(Shortcuts { manager, escape: None, trackpad, annotate, interact, canvas });
        if !problems.is_empty() {
            self.show_canvas();
            self.say(format!("Shortcut not available. {}", problems.join("; ")), None);
        }
    }

    fn displays(&self, event_loop: &ActiveEventLoop) -> Vec<Display> {
        let all: Vec<_> = event_loop.available_monitors().map(|m| Display::new(&m)).collect();
        let chosen: Vec<_> = all
            .iter()
            .filter(|d| self.settings.display.as_ref().is_none_or(|name| *name == d.name))
            .cloned()
            .collect();
        if chosen.is_empty() { all } else { chosen }
    }

    fn sync_overlays(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        let displays = self.displays(event_loop);
        if self.overlays.iter().map(|o| &o.display).eq(displays.iter()) {
            return Ok(());
        }
        let gpu = self.gpu.as_ref().context("the GPU is not ready")?;
        let mut old = std::mem::take(&mut self.overlays);
        for display in displays {
            let attributes = Window::default_attributes()
                .with_title("TRACK overlay")
                .with_decorations(false)
                .with_transparent(true)
                .with_resizable(false)
                .with_window_level(WindowLevel::AlwaysOnTop)
                .with_position(display.position)
                .with_inner_size(display.size);
            let host = Host::new(event_loop, gpu, attributes)?;
            platform::float_above_everything(&host.window, 1);
            platform::enable_drawing_input(&host.window);
            let surface = match old.iter().position(|o| o.display.name == display.name) {
                Some(i) => old.swap_remove(i).surface,
                None => Surface::default(),
            };
            self.overlays.push(Overlay { host, surface, display });
        }
        self.active = 0;
        Ok(())
    }

    fn set_mode(&mut self, event_loop: &ActiveEventLoop, mode: Mode) -> Result<()> {
        self.stop_dictation();
        self.ask.take_if(|ask| !ask.is_running());
        let was = std::mem::replace(&mut self.mode, mode);
        for overlay in &mut self.overlays {
            overlay.surface.finish();
            overlay.surface.commit_text(&self.settings);
        }
        if mode == Mode::Off {
            self.settings.finger_drawing = false;
            self.toolbar_shown = false;
            if let Some(app) = &self.return_to {
                app.activate();
            }
            for host in self.overlays.iter().map(|o| &o.host).chain(&self.toolbar) {
                host.window.set_visible(false);
            }
            platform::set_accessory(false);
            match (self.return_to.take(), &self.canvas) {
                (Some(_), Some(canvas)) if self.canvas_open => {
                    platform::show_behind(&canvas.host.window);
                }
                (None, _) if self.canvas_open => self.show_canvas(),
                (None, _) => platform::step_aside(),
                _ => {}
            }
            return Ok(());
        }
        if was == Mode::Off {
            self.return_to = FrontApp::current();
            platform::set_accessory(true);
            if let Some(canvas) = &self.canvas {
                canvas.host.window.set_visible(false);
            }
        }
        self.sync_overlays(event_loop)?;
        if was == Mode::Off
            && let Some((x, y)) = platform::cursor_position()
        {
            let cursor = LogicalPosition::new(x as i32, y as i32);
            let here = self.overlays.iter().position(|o| o.display.contains(cursor));
            self.active = here.unwrap_or(0);
        }
        if self.toolbar.is_none() {
            self.toolbar = Some(self.open_toolbar(event_loop)?);
        }
        for i in 0..self.overlays.len() {
            self.paint_overlay(event_loop, i);
            let window = &self.overlays[i].host.window;
            window.set_cursor_hittest(mode != Mode::Interacting)?;
            window.set_visible(true);
        }
        self.paint_toolbar(event_loop);
        self.sync_toolbar();
        self.focus_overlay();
        Ok(())
    }

    fn focus_overlay(&self) {
        if matches!(self.mode, Mode::Drawing | Mode::ChoosingArea)
            && let Some(overlay) = self.overlays.get(self.active)
        {
            overlay.host.window.focus_window();
        }
    }

    fn sync_escape(&mut self) {
        let wanted = matches!(self.mode, Mode::Drawing | Mode::ChoosingArea);
        let Some(keys) = &mut self.shortcuts else { return };
        let result = match keys.escape {
            None if wanted => {
                let key = HotKey::new(None, Code::Escape);
                keys.escape = Some(key);
                keys.manager.register(key)
            }
            Some(key) if !wanted => {
                keys.escape = None;
                keys.manager.unregister(key)
            }
            _ => return,
        };
        if let Err(error) = result {
            tracing::warn!("Esc works only in the focused window: {error}");
        }
    }

    fn sync_toolbar(&mut self) {
        let show = match self.mode {
            Mode::Off | Mode::ChoosingArea => false,
            Mode::Drawing => !self.settings.finger_drawing,
            Mode::Interacting => true,
        };
        if show != self.toolbar_shown
            && let Some(toolbar) = &self.toolbar
        {
            self.toolbar_shown = show;
            toolbar.window.set_visible(show);
            toolbar.window.request_redraw();
            self.focus_overlay();
        }
    }

    fn on_double_press(&mut self, event_loop: &ActiveEventLoop, press: DoublePress) {
        if !self.capabilities.touch_positions {
            self.show_canvas();
            return self.say("No trackpad found to draw with.", None);
        }
        match press {
            DoublePress::Held => self.run(event_loop, Command::ChooseArea),
            DoublePress::Quick => {
                self.settings.finger_drawing = true;
                self.try_mode(event_loop, Mode::Drawing);
                self.redraw_all();
            }
        }
    }

    fn is_typing(&self) -> bool {
        let canvas = self.canvas.iter().map(|c| (&c.host, &c.surface));
        canvas
            .chain(self.overlays.iter().map(|o| (&o.host, &o.surface)))
            .any(|(h, s)| h.focused && (s.is_editing_text() || h.ctx.egui_wants_keyboard_input()))
    }

    fn try_mode(&mut self, event_loop: &ActiveEventLoop, mode: Mode) {
        if let Err(error) = self.set_mode(event_loop, mode) {
            self.overlays.clear();
            self.toolbar = None;
            self.mode = Mode::Off;
            self.settings.finger_drawing = false;
            self.toolbar_shown = false;
            platform::set_accessory(false);
            self.show_canvas();
            self.say(format!("Could not draw on screen: {error:#}"), None);
        }
    }

    fn open_toolbar(&self, event_loop: &ActiveEventLoop) -> Result<Host> {
        let gpu = self.gpu.as_ref().context("the GPU is not ready")?;
        let attributes = Window::default_attributes()
            .with_title("TRACK toolbar")
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_inner_size(LogicalSize::new(940.0, 48.0));
        let host = Host::new(event_loop, gpu, attributes)?;
        platform::float_above_everything(&host.window, 2);
        let display = &self.overlays.get(self.active).context("no display")?.display;
        let width = host.window.outer_size().to_logical::<i32>(host.window.scale_factor()).width;
        let default = LogicalPosition::new(
            display.position.x + (display.size.width - width) / 2,
            display.position.y + 60,
        );
        let saved = self.settings.toolbar_pos.map(|[x, y]| LogicalPosition::new(x, y));
        let on_screen = |p: &LogicalPosition<i32>| {
            event_loop
                .available_monitors()
                .any(|m| Display::new(&m).contains(LogicalPosition::new(p.x + 100, p.y + 40)))
        };
        host.window.set_outer_position(saved.filter(on_screen).unwrap_or(default));
        Ok(host)
    }

    fn show_canvas(&mut self) {
        self.canvas_open = true;
        if let Some(canvas) = &self.canvas {
            canvas.host.window.set_visible(true);
            canvas.host.window.set_minimized(false);
            canvas.host.window.focus_window();
            canvas.host.window.request_redraw();
        }
    }

    fn egui_theme(&self) -> egui::ThemePreference {
        match self.settings.theme {
            Theme::System => egui::ThemePreference::System,
            Theme::Light => egui::ThemePreference::Light,
            Theme::Dark => egui::ThemePreference::Dark,
        }
    }

    fn paint_canvas(&mut self, event_loop: &ActiveEventLoop) {
        let theme = self.egui_theme();
        let displays: Vec<_> = event_loop.available_monitors().filter_map(|m| m.name()).collect();
        let Some(Canvas { host, surface, settings_open, search }) = &mut self.canvas else {
            return;
        };
        host.ctx.set_theme(theme);
        let mut commands = Vec::new();
        let status = Status {
            capabilities: self.capabilities,
            displays: &displays,
            can_undo: surface.doc.can_undo(),
            can_redo: surface.doc.can_redo(),
            zoom: surface.view.zoom,
            message: self.message.as_ref(),
            languages: &self.languages,
            listening: self.dictation.is_some(),
        };
        let settings = &mut self.settings;
        let before = settings.clone();
        let pressure = self.pressure;
        let clear = ui::paper(&host.ctx);
        let (can, listening) = (self.capabilities, self.dictation.is_some());
        let mut ask = self.ask.as_mut().filter(|_| self.mode == Mode::Off);
        host.paint(clear, |ui| {
            ui::shortcuts(ui.ctx(), settings, &mut commands);
            ui::canvas_panels(ui, settings, settings_open, &status, &mut commands);
            surface.show(
                ui,
                settings,
                !settings.finger_drawing,
                pressure,
                Some(settings.background),
            );
            if let (true, Some(rect)) = (settings.finger_drawing, surface.rect) {
                ui::finger_area(ui, area::fit(rect, can.trackpad_aspect), settings, false, None);
            }
            if let Some(search) = search {
                search::bar(ui, search, surface, can.handwriting, &mut commands);
            }
            if let Some(ask) = &mut ask {
                ask::bar(ui.ctx(), ask, settings, can.speech, listening, &mut commands);
            }
        });
        if std::mem::take(&mut surface.dirty) {
            *search = None;
            self.save_at = Some(Instant::now() + SAVE_DELAY);
        }
        self.after_paint(event_loop, before, commands);
    }

    fn paint_overlay(&mut self, event_loop: &ActiveEventLoop, index: usize) {
        let theme = self.egui_theme();
        let Some(Overlay { host, surface, .. }) = self.overlays.get_mut(index) else { return };
        host.ctx.set_theme(theme);
        let mut commands = Vec::new();
        let settings = &mut self.settings;
        let before = settings.clone();
        let (pressure, mode, aspect) =
            (self.pressure, self.mode, self.capabilities.trackpad_aspect);
        let edits_area = mode == Mode::ChoosingArea && index == self.active;
        let mut start = false;
        let (speech, listening) = (self.capabilities.speech, self.dictation.is_some());
        let mut ask = self.ask.as_mut().filter(|_| index == self.active);
        let note = self.message.as_ref().map(|(text, _)| text.as_str());
        host.paint(egui::Color32::TRANSPARENT, |ui| {
            ui::shortcuts(ui.ctx(), settings, &mut commands);
            let screen = ui.max_rect();
            let pointer = mode == Mode::Drawing && !settings.finger_drawing;
            surface.show(ui, settings, pointer, pressure, None);
            if edits_area {
                start |= area::editor(ui, &mut settings.area, aspect, ui::ACCENT);
            } else if mode == Mode::Drawing && settings.finger_drawing {
                if index == self.active {
                    let area = area::restore(settings.area, screen, aspect);
                    ui::finger_area(ui, area, settings, ask.is_none(), note);
                }
            } else if mode == Mode::Drawing {
                let stroke = (3.0, ui::ACCENT);
                ui.painter().rect_stroke(screen, 0.0, stroke, egui::StrokeKind::Inside);
            }
            if let Some(ask) = &mut ask {
                ask::bar(ui.ctx(), ask, settings, speech, listening, &mut commands);
            }
        });
        if std::mem::take(&mut surface.dirty) {
            self.active = index;
            if let Some(toolbar) = &self.toolbar {
                toolbar.window.request_redraw();
            }
        }
        self.after_paint(event_loop, before, commands);
        if start {
            self.on_double_press(event_loop, DoublePress::Quick);
        }
    }

    fn paint_toolbar(&mut self, event_loop: &ActiveEventLoop) {
        let theme = self.egui_theme();
        let Some(host) = &mut self.toolbar else { return };
        host.ctx.set_theme(theme);
        let doc = self.overlays.get(self.active).map(|o| &o.surface.doc);
        let status = Status {
            capabilities: self.capabilities,
            displays: &[],
            can_undo: doc.is_some_and(Document::can_undo),
            can_redo: doc.is_some_and(Document::can_redo),
            zoom: 1.0,
            message: self.message.as_ref(),
            languages: &[],
            listening: self.dictation.is_some(),
        };
        let settings = &mut self.settings;
        let before = settings.clone();
        let drawing = self.mode == Mode::Drawing;
        let mut commands = Vec::new();
        let mut size = egui::Vec2::ZERO;
        host.paint(egui::Color32::TRANSPARENT, |ui| {
            ui::shortcuts(ui.ctx(), settings, &mut commands);
            size = ui::toolbar(ui, settings, drawing, &status, &mut commands);
        });
        let wanted = LogicalSize::new(f64::from(size.x.ceil()), f64::from(size.y.ceil()))
            .to_physical::<u32>(host.window.scale_factor());
        if wanted != host.window.inner_size() {
            let _ = host.window.request_inner_size(wanted);
            host.window.request_redraw();
        }
        self.after_paint(event_loop, before, commands);
    }

    fn after_paint(
        &mut self,
        event_loop: &ActiveEventLoop,
        before: Settings,
        commands: Vec<Command>,
    ) {
        if self.settings != before {
            self.save_at = Some(Instant::now() + SAVE_DELAY);
        }
        if self.settings.assistants != before.assistants {
            self.sync_bridge();
        }
        if self.settings != before || !commands.is_empty() {
            self.redraw_all();
        }
        for command in commands {
            self.run(event_loop, command);
        }
    }

    fn surface(&mut self) -> Option<&mut Surface> {
        if self.mode == Mode::Off {
            self.canvas.as_mut().map(|c| &mut c.surface)
        } else {
            self.overlays.get_mut(self.active).map(|o| &mut o.surface)
        }
    }

    fn edit(&mut self, edit: impl FnOnce(&mut Surface)) {
        if let Some(surface) = self.surface() {
            edit(surface);
        }
    }

    fn run(&mut self, event_loop: &ActiveEventLoop, command: Command) {
        match command {
            Command::Undo => self.edit(|s| s.edit(Document::undo)),
            Command::Redo => self.edit(|s| s.edit(Document::redo)),
            Command::Clear if self.mode == Mode::Off => self.edit(|s| s.edit(Document::clear)),
            Command::Clear => {
                for overlay in &mut self.overlays {
                    overlay.surface.edit(Document::clear);
                }
            }
            Command::DeleteSelected => self.edit(Surface::delete_selected),
            Command::ResetView => {
                if self.mode == Mode::Off {
                    self.edit(|s| s.view = track_core::Viewport::default());
                }
            }
            Command::Export(format) => self.export(format),
            Command::ToggleAnnotation => {
                let mode = if self.mode == Mode::Off { Mode::Drawing } else { Mode::Off };
                self.try_mode(event_loop, mode);
            }
            Command::ToggleInteraction => match self.mode {
                Mode::Off => {}
                Mode::Drawing => self.try_mode(event_loop, Mode::Interacting),
                Mode::Interacting | Mode::ChoosingArea => self.try_mode(event_loop, Mode::Drawing),
            },
            Command::ChooseArea => {
                self.settings.finger_drawing = false;
                self.try_mode(event_loop, Mode::ChoosingArea);
            }
            Command::RequestKeyAccess => platform::request_key_access(),
            Command::ToggleVoice => {
                if self.dictation.is_some() {
                    self.stop_dictation();
                } else if self.capabilities.speech {
                    self.asking_permission = true;
                    self.sync_hittest();
                    let proxy = self.proxy.clone();
                    platform::ask_to_listen(move |allowed| {
                        let _ = proxy.send_event(AppEvent::MayListen(allowed));
                    });
                } else {
                    self.say("Voice needs the TRACK app on macOS.", None);
                }
            }
            Command::OpenAsk if self.ask.is_some() || self.mode == Mode::ChoosingArea => {}
            Command::OpenAsk => {
                let settings = self.settings.clone();
                self.edit(|s| {
                    s.finish();
                    s.commit_text(&settings);
                });
                self.stop_dictation();
                self.ask = Some(Ask::open());
                self.focus_overlay();
            }
            Command::Ask(job) => self.ask_assistant(&job),
            Command::Find => self.find(),
            Command::Escape if self.ask.is_some() => {
                self.stop_dictation();
                match &mut self.ask {
                    Some(ask) if ask.is_running() => ask.stop(),
                    _ => self.ask = None,
                }
            }
            Command::Escape if self.dictation.is_some() => self.stop_dictation(),
            Command::Escape if self.mode == Mode::Off && self.close_search() => {}
            Command::Escape => {
                let settings = self.settings.clone();
                let typing = self.surface().is_some_and(|s| s.is_editing_text());
                if typing {
                    self.edit(|s| s.commit_text(&settings));
                } else if self.mode != Mode::Off {
                    self.try_mode(event_loop, Mode::Off);
                } else {
                    self.settings.finger_drawing = false;
                }
            }
            Command::MoveToolbar(delta) => {
                if let Some(host) = &self.toolbar
                    && let Ok(at) = host.window.outer_position()
                {
                    let at = at.to_logical::<f32>(host.window.scale_factor());
                    let to = LogicalPosition::new((at.x + delta.x) as i32, (at.y + delta.y) as i32);
                    host.window.set_outer_position(to);
                    self.settings.toolbar_pos = Some([to.x, to.y]);
                }
            }
            Command::ApplyHotkeys => {
                self.message = None;
                self.apply_hotkeys();
                if self.message.is_none() {
                    self.say("Shortcuts updated", None);
                }
            }
            Command::Reveal(path) => {
                if let Err(error) = platform::reveal_in_file_manager(&path) {
                    self.say(format!("Could not open Finder: {error}"), None);
                }
            }
        }
        self.redraw_all();
    }

    fn sync_hittest(&self) {
        let takes_pointer = self.mode != Mode::Interacting && !self.asking_permission;
        for overlay in &self.overlays {
            if let Err(error) = overlay.host.window.set_cursor_hittest(takes_pointer) {
                tracing::warn!("could not change who gets clicks: {error}");
            }
        }
    }

    fn ask_assistant(&mut self, job: &Job) {
        self.stop_dictation();
        self.sync_bridge();
        let surface = if self.mode == Mode::Off { "canvas" } else { "screen" };
        let folder = self.files.folder();
        if let Some(ask) = &mut self.ask
            && let Err(error) = ask.start(job, surface, &folder, &self.proxy)
        {
            ask.error = Some(format!("{error:#}"));
        }
    }

    fn find(&mut self) {
        if self.mode != Mode::Off {
            return;
        }
        let Some(canvas) = &mut self.canvas else { return };
        canvas.surface.finish();
        canvas.surface.commit_text(&self.settings);
        self.settings.finger_drawing = false;
        self.searches += 1;
        canvas.search = Some(Search::open(self.searches));
        let (run, items) = (self.searches, canvas.surface.doc.items().to_vec());
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let _ = proxy.send_event(AppEvent::Read(run, search::read(&items)));
        });
    }

    fn close_search(&mut self) -> bool {
        self.canvas.as_mut().is_some_and(|c| c.search.take().is_some())
    }

    fn export(&mut self, format: Format) {
        let mut jobs = Vec::new();
        if self.mode == Mode::Off {
            if let Some(surface) = self.canvas.as_ref().map(|c| &c.surface)
                && let Some(bounds) = surface.doc.bounds()
            {
                jobs.push((surface.doc.items().to_vec(), bounds.expand(16.0), 2.0));
            }
        } else {
            for overlay in self.overlays.iter().filter(|o| !o.surface.doc.is_empty()) {
                let scale = overlay.host.window.scale_factor() as f32;
                let size = overlay.host.window.inner_size().to_logical::<f32>(scale.into());
                let view =
                    Bounds { min: Point::default(), max: Point::new(size.width, size.height) };
                jobs.push((overlay.surface.doc.items().to_vec(), view, scale));
            }
        }
        if jobs.is_empty() {
            return self.say("Nothing to export yet. Draw something first.", None);
        }
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            for (items, view, scale) in jobs {
                let result = files::export(&items, view, scale, format);
                let _ = proxy.send_event(AppEvent::Exported(result));
            }
        });
    }

    fn finger_target(&mut self) -> Option<(&mut Surface, &Host)> {
        let writing = self.ask.as_ref().is_some_and(|ask| !ask.is_running());
        if !self.settings.finger_drawing || writing || self.asking_permission {
            return None;
        }
        let (surface, host) = match self.mode {
            Mode::Off => self.canvas.as_mut().map(|c| (&mut c.surface, &c.host))?,
            Mode::Drawing => {
                let index = self.overlays.iter().position(|o| o.host.focused)?;
                self.active = index;
                let overlay = &mut self.overlays[index];
                (&mut overlay.surface, &overlay.host)
            }
            Mode::Interacting | Mode::ChoosingArea => return None,
        };
        (host.focused && !surface.is_editing_text()).then_some((surface, host))
    }

    fn on_touch(&mut self, frame: TouchFrame) {
        let pos = frame.pos.map(|(x, y)| Point::new(x, y));
        let phase = self.touch.frame(frame.contacts, pos);
        let settings = self.settings.clone();
        let Some((phase, at)) = phase else { return };
        let (on_screen, aspect) = (self.mode != Mode::Off, self.capabilities.trackpad_aspect);
        let Some((surface, host)) = self.finger_target() else { return };
        let Some(rect) = surface.rect.map(|r| map_area(&settings, on_screen, r, aspect)) else {
            return;
        };
        let pos = area::place(rect, egui::pos2(at.x, at.y));
        let pos = Point::new(pos.x, pos.y);
        tracing::debug!("finger {phase:?} at {:.3}, {:.3}", at.x, at.y);
        let source = InputSource::TrackpadTouch;
        surface.sample(PointerSample { pos, pressure: None, phase, source }, &settings);
        host.window.request_redraw();
    }

    fn sync_cursor(&mut self) {
        let freeze = self.finger_target().is_some();
        if freeze != self.cursor_frozen {
            self.cursor_frozen = freeze;
            if let Some((surface, host)) = self.finger_target()
                && let Some(center) = surface.rect.map(|r| r.center())
            {
                let center = LogicalPosition::new(center.x, center.y);
                if let Err(error) = host.window.set_cursor_position(center) {
                    tracing::warn!("could not move the cursor: {error}");
                }
            }
            platform::freeze_cursor(freeze);
            if !freeze {
                self.edit(Surface::finish);
            }
        }
    }

    fn save(&mut self) {
        self.save_at = None;
        if let Some(saver) = self.saver.take() {
            let _ = saver.join();
        }
        if let Some(canvas) = &self.canvas {
            let (items, path) = (canvas.surface.doc.items().to_vec(), self.files.canvas_path());
            self.saver = Some(std::thread::spawn(move || {
                if let Err(error) = files::save_canvas(&path, &items) {
                    tracing::error!("the canvas was not saved: {error:#}");
                }
            }));
        }
    }

    fn save_settings(&mut self) {
        if self.settings != self.saved_settings {
            if let Err(error) = self.files.save_settings(&self.settings) {
                tracing::error!("settings were not saved: {error:#}");
            }
            self.saved_settings = self.settings.clone();
        }
    }
}

fn map_area(settings: &Settings, on_screen: bool, rect: egui::Rect, aspect: f32) -> egui::Rect {
    if on_screen { area::restore(settings.area, rect, aspect) } else { area::fit(rect, aspect) }
}

impl ApplicationHandler<AppEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.canvas.is_none()
            && let Err(error) = self.start(event_loop)
        {
            let problem = format!("TRACK could not start: {error:#}");
            tracing::error!("{problem}");
            platform::show_problem(&problem);
            event_loop.exit();
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: AppEvent) {
        match event {
            AppEvent::Touch(frame) => self.on_touch(frame),
            AppEvent::Key(key) => {
                if let Some(press) = self.space.key(key.space, key.down, Instant::now()) {
                    self.on_double_press(event_loop, press);
                }
            }
            AppEvent::Exported(Ok(path)) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                self.say(format!("Saved {name}"), Some(path.clone()));
            }
            AppEvent::Assistant(Request { action, on, reply }) => {
                let _ = reply.send(self.assist(event_loop, action, on));
            }
            AppEvent::MayListen(allowed) => {
                self.asking_permission = false;
                self.sync_hittest();
                self.focus_overlay();
                if allowed {
                    self.start_dictation();
                } else {
                    self.voice_problem(
                        "Allow TRACK under Speech Recognition and Microphone in System Settings, \
                         Privacy & Security.",
                    );
                }
            }
            AppEvent::Answered(id, answer) => {
                if let Some(reply) = self.ask.as_mut().and_then(|ask| ask.finish(id, &answer)) {
                    self.ask = None;
                    self.show_message(reply, None);
                }
                self.redraw_all();
            }
            AppEvent::Read(run, notes) => {
                let search = self.canvas.as_mut().and_then(|c| c.search.as_mut());
                if let Some(search) = search.filter(|s| s.run == run) {
                    search.notes = Some(notes);
                }
                self.redraw_all();
            }
            AppEvent::Speech(speech) => self.on_speech(speech),
            AppEvent::Exported(Err(error)) => self.say(format!("Export failed: {error:#}"), None),
            AppEvent::Hotkey(event) if event.state() == HotKeyState::Pressed => {
                let Some(keys) = &self.shortcuts else { return };
                let is = |key: &Option<HotKey>| key.is_some_and(|k| k.id() == event.id());
                if is(&keys.escape) {
                    self.run(event_loop, Command::Escape);
                } else if is(&keys.trackpad) {
                    if self.mode == Mode::Drawing && self.settings.finger_drawing {
                        self.try_mode(event_loop, Mode::Off);
                    } else {
                        self.on_double_press(event_loop, DoublePress::Quick);
                    }
                } else if is(&keys.annotate) {
                    self.run(event_loop, Command::ToggleAnnotation);
                } else if is(&keys.interact) {
                    self.run(event_loop, Command::ToggleInteraction);
                } else if is(&keys.canvas) {
                    if self.mode == Mode::Off {
                        self.show_canvas();
                    } else {
                        self.return_to = None;
                        self.canvas_open = true;
                        self.try_mode(event_loop, Mode::Off);
                    }
                }
            }
            AppEvent::Hotkey(_) => {}
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::TouchpadPressure { pressure, stage: 1.., .. } => {
                self.pressure = Some(pressure);
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state: ElementState::Pressed,
                ..
            } => {
                self.pressure = self.capabilities.pressure.then_some(0.2);
            }
            WindowEvent::KeyboardInput { event: ref key, is_synthetic: false, .. }
                if !key.repeat && !self.is_typing() =>
            {
                let space = key.physical_key == PhysicalKey::Code(KeyCode::Space);
                let press = self.space.key(space, key.state.is_pressed(), Instant::now());
                if let Some(press) = press {
                    self.on_double_press(event_loop, press);
                }
            }
            _ => {}
        }
        let is = |host: &Host| host.window.id() == id;
        let redraw = matches!(event, WindowEvent::RedrawRequested);
        if let Some(canvas) = self.canvas.as_mut().filter(|c| is(&c.host)) {
            if event == WindowEvent::CloseRequested {
                self.canvas_open = false;
                canvas.host.window.set_visible(false);
            }
            canvas.host.on_event(&event);
            if redraw {
                self.paint_canvas(event_loop);
            }
        } else if let Some(index) = self.overlays.iter().position(|o| is(&o.host)) {
            self.overlays[index].host.on_event(&event);
            if redraw {
                self.paint_overlay(event_loop, index);
            }
        } else if let Some(toolbar) = self.toolbar.as_mut().filter(|t| is(t)) {
            toolbar.on_event(&event);
            if redraw {
                self.paint_toolbar(event_loop);
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        if let Some(press) = self.space.tick(now) {
            self.on_double_press(event_loop, press);
        }
        self.sync_escape();
        self.sync_toolbar();
        self.sync_cursor();
        if self.message_until.is_some_and(|t| t <= now) {
            self.message_until = None;
            self.message = None;
            self.redraw_all();
        }
        if self.save_at.is_some_and(|t| t <= now) {
            self.save();
            self.save_settings();
        }
        let mut wake: Vec<Instant> = self.message_until.into_iter().chain(self.save_at).collect();
        wake.extend(self.space.deadline());
        if self.mode != Mode::Off {
            if self.check_displays_at <= now {
                self.check_displays_at = now + DISPLAY_CHECK;
                let displays = self.displays(event_loop);
                if !self.overlays.iter().map(|o| &o.display).eq(displays.iter()) {
                    self.try_mode(event_loop, self.mode);
                }
            }
            wake.push(self.check_displays_at);
        }
        let overlays = self.overlays.iter_mut().map(|o| &mut o.host);
        for host in
            self.canvas.iter_mut().map(|c| &mut c.host).chain(overlays).chain(&mut self.toolbar)
        {
            match host.repaint_at {
                Some(at) if at <= now => {
                    host.repaint_at = None;
                    host.window.request_redraw();
                }
                at => wake.extend(at),
            }
        }
        event_loop.set_control_flow(match wake.into_iter().min() {
            Some(at) => ControlFlow::WaitUntil(at),
            None => ControlFlow::Wait,
        });
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        platform::freeze_cursor(false);
        self.bridge = None;
        self.dictation = None;
        self.ask = None;
        let settings = self.settings.clone();
        if let Some(canvas) = &mut self.canvas {
            canvas.surface.finish();
            canvas.surface.commit_text(&settings);
        }
        self.save();
        if let Some(saver) = self.saver.take() {
            let _ = saver.join();
        }
        self.save_settings();
    }
}
