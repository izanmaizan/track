#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Capabilities {
    pub trackpad: bool,
    pub trackpad_aspect: f32,
    pub pressure: bool,
    pub touch_positions: bool,
    pub click_through: bool,
    pub keys_in_other_apps: bool,
    pub virtual_pen: bool,
    pub speech: bool,
    pub handwriting: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TouchFrame {
    pub contacts: usize,
    pub pos: Option<(f32, f32)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Speech {
    Heard(String),
    Finished,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub guesses: Vec<String>,
    pub area: [f32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyFrame {
    pub space: bool,
    pub down: bool,
}
