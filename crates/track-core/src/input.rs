use std::time::{Duration, Instant};

use crate::Point;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputSource {
    Pointer,
    TrackpadTouch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerPhase {
    Started,
    Moved,
    Ended,
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerSample {
    pub pos: Point,
    pub pressure: Option<f32>,
    pub phase: PointerPhase,
    pub source: InputSource,
}

#[derive(Clone, Copy, Debug)]
pub struct Smoother {
    last: Point,
    amount: f32,
}

impl Smoother {
    pub fn new(start: Point, amount: f32) -> Self {
        Self { last: start, amount: amount.clamp(0.0, 1.0) * 0.85 }
    }

    pub fn push(&mut self, raw: Point) -> Point {
        self.last = raw.lerp(self.last, self.amount);
        self.last
    }
}

pub fn pressure_to_width(pressure: Option<f32>) -> f32 {
    pressure.map_or(1.0, |p| 0.35 + 0.95 * p.clamp(0.0, 1.0))
}

#[derive(Debug, Default)]
pub struct TouchTracker {
    drawing: Option<Point>,
    blocked: bool,
}

impl TouchTracker {
    pub fn frame(&mut self, contacts: usize, pos: Option<Point>) -> Option<(PointerPhase, Point)> {
        match (contacts, pos) {
            (0, _) => {
                self.blocked = false;
                self.drawing.take().map(|last| (PointerPhase::Ended, last))
            }
            (1, Some(pos)) if !self.blocked => match self.drawing.replace(pos) {
                None => Some((PointerPhase::Started, pos)),
                Some(last) if last == pos => None,
                Some(_) => Some((PointerPhase::Moved, pos)),
            },
            (1, _) => None,
            _ => {
                self.blocked = true;
                self.drawing.take().map(|last| (PointerPhase::Cancelled, last))
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoublePress {
    Quick,
    Held,
}

#[derive(Debug, Default)]
pub struct DoublePressDetector {
    last_other_key: Option<Instant>,
    first: Option<Instant>,
    second: Option<Instant>,
}

impl DoublePressDetector {
    const GAP: Duration = Duration::from_millis(400);
    const HOLD: Duration = Duration::from_millis(400);
    const PAUSE_AFTER_TYPING: Duration = Duration::from_millis(800);

    pub fn key(&mut self, space: bool, down: bool, now: Instant) -> Option<DoublePress> {
        if !space {
            if down {
                *self = Self { last_other_key: Some(now), ..Self::default() };
            }
            return None;
        }
        if !down {
            return self.second.take().map(|_| DoublePress::Quick);
        }
        let typing =
            self.last_other_key.is_some_and(|t| now.duration_since(t) < Self::PAUSE_AFTER_TYPING);
        match self.first.take() {
            Some(first) if now.duration_since(first) <= Self::GAP => self.second = Some(now),
            _ if !typing => self.first = Some(now),
            _ => {}
        }
        None
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.second.map(|t| t + Self::HOLD)
    }

    pub fn tick(&mut self, now: Instant) -> Option<DoublePress> {
        self.deadline().filter(|t| *t <= now)?;
        self.second = None;
        Some(DoublePress::Held)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn double_press_tells_quick_held_and_typing_apart() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut d = DoublePressDetector::default();
        let press = |d: &mut DoublePressDetector, down, up| {
            d.key(true, true, at(down));
            d.key(true, false, at(up))
        };
        assert_eq!(press(&mut d, 0, 60), None);
        assert_eq!(press(&mut d, 200, 260), Some(DoublePress::Quick));
        assert_eq!(press(&mut d, 350, 400), None, "a third press starts over");

        press(&mut d, 2000, 2060);
        d.key(true, true, at(2200));
        assert_eq!(d.tick(at(2500)), None);
        assert_eq!(d.tick(at(2600)), Some(DoublePress::Held));
        assert_eq!(d.key(true, false, at(2700)), None, "letting go is not a second command");

        press(&mut d, 4000, 4050);
        assert_eq!(press(&mut d, 4900, 4950), None, "too slow");

        d.key(false, true, at(6000));
        press(&mut d, 6100, 6150);
        assert_eq!(press(&mut d, 6250, 6300), None, "two spaces after a word");
        press(&mut d, 8000, 8050);
        d.key(false, true, at(8100));
        assert_eq!(press(&mut d, 8200, 8250), None, "a key in between");
    }

    #[test]
    fn one_finger_draws_and_a_second_finger_cancels() {
        let p = |x| Point::new(x, 0.5);
        let mut t = TouchTracker::default();
        assert_eq!(t.frame(1, Some(p(0.1))), Some((PointerPhase::Started, p(0.1))));
        assert_eq!(t.frame(1, Some(p(0.1))), None);
        assert_eq!(t.frame(1, Some(p(0.2))), Some((PointerPhase::Moved, p(0.2))));
        assert_eq!(t.frame(0, None), Some((PointerPhase::Ended, p(0.2))));
        t.frame(1, Some(p(0.3)));
        assert_eq!(t.frame(2, Some(p(0.3))), Some((PointerPhase::Cancelled, p(0.3))));
        assert_eq!(t.frame(1, Some(p(0.4))), None, "lifting one of two fingers must not draw");
        assert_eq!(t.frame(0, None), None);
        assert_eq!(t.frame(1, Some(p(0.4))), Some((PointerPhase::Started, p(0.4))));
    }

    #[test]
    fn smoothing_reduces_jitter_and_zero_is_raw() {
        let jitter = |amount| {
            let mut s = Smoother::new(Point::default(), amount);
            (1..100)
                .map(|i| s.push(Point::new(i as f32, if i % 2 == 0 { 2.0 } else { -2.0 })).y.abs())
                .sum::<f32>()
        };
        assert_eq!(jitter(0.0), 198.0);
        assert!(jitter(0.6) < 90.0);
    }

    #[test]
    fn pressure_mapping_is_monotonic_and_clamped() {
        assert_eq!(pressure_to_width(None), 1.0);
        assert!(pressure_to_width(Some(0.1)) < pressure_to_width(Some(0.9)));
        assert_eq!(pressure_to_width(Some(7.0)), pressure_to_width(Some(1.0)));
    }
}
