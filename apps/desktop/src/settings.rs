use serde::{Deserialize, Serialize};
use track_core::Shape;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    Select,
    #[default]
    Pen,
    Highlighter,
    Eraser,
    Shape(Shape),
    Text,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Background {
    Blank,
    #[default]
    Dots,
    Grid,
    Lines,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Brush {
    pub color: [u8; 3],
    pub width: f32,
    pub opacity: f32,
}

impl Brush {
    pub fn rgba(self) -> [u8; 4] {
        let [r, g, b] = self.color;
        [r, g, b, (self.opacity * 255.0).round() as u8]
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hotkeys {
    pub trackpad: String,
    pub annotate: String,
    pub interact: String,
    pub canvas: String,
}

impl Default for Hotkeys {
    fn default() -> Self {
        let (trackpad, main) =
            if cfg!(target_os = "macos") { ("Option+Tab", "Cmd") } else { ("Ctrl+Alt+D", "Ctrl") };
        Self {
            trackpad: trackpad.into(),
            annotate: format!("{main}+Shift+A"),
            interact: format!("{main}+Shift+D"),
            canvas: format!("{main}+Shift+C"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    #[serde(skip)]
    pub tool: Tool,
    pub theme: Theme,
    pub background: Background,
    pub eraser_width: f32,
    pub text_size: f32,
    pub smoothing: f32,
    pub use_pressure: bool,
    #[serde(skip)]
    pub finger_drawing: bool,
    pub area: Option<[f32; 3]>,
    pub display: Option<String>,
    pub toolbar_pos: Option<[i32; 2]>,
    pub assistants: bool,
    pub voice_language: Option<String>,
    pub voice_online: bool,
    pub pen: Brush,
    pub highlighter: Brush,
    pub hotkeys: Hotkeys,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            tool: Tool::Pen,
            theme: Theme::System,
            background: Background::Dots,
            eraser_width: 24.0,
            text_size: 24.0,
            smoothing: 0.5,
            use_pressure: true,
            finger_drawing: false,
            area: None,
            display: None,
            toolbar_pos: None,
            assistants: false,
            voice_language: None,
            voice_online: false,
            pen: Brush { color: [229, 72, 45], width: 4.0, opacity: 1.0 },
            highlighter: Brush { color: [255, 208, 0], width: 22.0, opacity: 0.4 },
            hotkeys: Hotkeys::default(),
        }
    }
}

pub const WIDTHS: std::ops::RangeInclusive<f32> = 1.0..=80.0;
pub const TEXT_SIZES: std::ops::RangeInclusive<f32> = 8.0..=160.0;

impl Settings {
    pub fn brush(&self) -> Brush {
        if self.tool == Tool::Highlighter { self.highlighter } else { self.pen }
    }

    pub fn brush_mut(&mut self) -> &mut Brush {
        if self.tool == Tool::Highlighter { &mut self.highlighter } else { &mut self.pen }
    }

    pub fn sanitized(mut self) -> Self {
        let clamp = |v: &mut f32, range: std::ops::RangeInclusive<f32>| {
            *v = if v.is_finite() { v.clamp(*range.start(), *range.end()) } else { *range.start() };
        };
        clamp(&mut self.eraser_width, WIDTHS);
        clamp(&mut self.text_size, TEXT_SIZES);
        self.area = self.area.filter(|a| a.iter().all(|v| v.is_finite()));
        clamp(&mut self.smoothing, 0.0..=1.0);
        for brush in [&mut self.pen, &mut self.highlighter] {
            clamp(&mut brush.width, WIDTHS);
            clamp(&mut brush.opacity, 0.05..=1.0);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_and_bad_values_are_repaired() {
        let settings = Settings { display: Some("Built-in".into()), ..Settings::default() };
        let text = toml::to_string(&settings).unwrap();
        assert_eq!(toml::from_str::<Settings>(&text).unwrap(), settings);
        let odd: Settings = toml::from_str("smoothing = nan\neraser_width = 9999.0").unwrap();
        let odd = odd.sanitized();
        assert_eq!((odd.smoothing, odd.eraser_width), (0.0, 80.0));
        assert_eq!(odd.hotkeys, Hotkeys::default());
    }

    #[test]
    fn default_hotkeys_parse() {
        let keys = Hotkeys::default();
        for key in [keys.trackpad, keys.annotate, keys.interact, keys.canvas] {
            key.parse::<global_hotkey::hotkey::HotKey>().unwrap();
        }
    }
}
