use std::sync::Arc;

use anyhow::{Result, anyhow};
use egui::{Align2, CornerRadius, Frame, Key, Margin, Rect, Stroke, Ui, pos2, vec2};
use egui_phosphor::regular as icon;
use track_core::{Bounds, Item, Kind, Point};

use crate::{files, platform, surface::Surface, ui};

const WORD_GAP: f32 = 60.0;
const PICTURE_SIDE: f32 = 2400.0;

pub struct Note {
    texts: Vec<String>,
    area: Bounds,
}

pub struct Search {
    pub run: u64,
    pub notes: Option<Result<Vec<Note>>>,
    query: String,
    current: usize,
    focus: bool,
}

impl Search {
    pub fn open(run: u64) -> Self {
        Self { run, notes: None, query: String::new(), current: 0, focus: true }
    }

    fn matches(&self, items: &[Arc<Item>]) -> Vec<Bounds> {
        let query = plain(&self.query);
        if query.is_empty() {
            return Vec::new();
        }
        let typed = items.iter().filter_map(|item| match &item.kind {
            Kind::Text { text, .. } if plain(text).contains(&query) => Some(item.bounds()),
            _ => None,
        });
        let notes = self.notes.iter().flatten().flatten();
        let written =
            notes.filter(|n| n.texts.iter().any(|t| plain(t).contains(&query))).map(|n| n.area);
        let mut found: Vec<_> = typed.chain(written).collect();
        found.sort_by(|a, b| a.min.y.total_cmp(&b.min.y).then(a.min.x.total_cmp(&b.min.x)));
        found
    }
}

fn plain(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect()
}

pub fn read(items: &[Arc<Item>]) -> Result<Vec<Note>> {
    let mut notes = Vec::new();
    for (ink, area) in groups(items) {
        let view = area.expand(24.0);
        let scale = (PICTURE_SIDE / view.width().max(view.height())).min(2.0);
        let picture = files::picture(&ink, view, scale, "#ffffff")?;
        for line in platform::read_handwriting(&picture).map_err(|e| anyhow!(e))? {
            let [x0, y0, x1, y1] = line.area;
            let at = |x: f32, y: f32| {
                Point::new(view.min.x + x * view.width(), view.min.y + y * view.height())
            };
            notes.push(Note {
                texts: line.guesses,
                area: Bounds { min: at(x0, y0), max: at(x1, y1) },
            });
        }
    }
    Ok(notes)
}

fn groups(items: &[Arc<Item>]) -> Vec<(Vec<Arc<Item>>, Bounds)> {
    let mut groups: Vec<(Vec<Arc<Item>>, Bounds)> = Vec::new();
    for item in items {
        if !matches!(item.kind, Kind::Freehand(_)) || item.color[3] < 128 {
            continue;
        }
        let mut ink = vec![Arc::new(Item { color: [0, 0, 0, 255], ..Item::clone(item) })];
        let mut area = item.bounds();
        while let Some(near) = groups.iter().position(|g| g.1.expand(WORD_GAP).intersects(area)) {
            let (more, wider) = groups.swap_remove(near);
            ink.extend(more);
            area = area.union(wider);
        }
        groups.push((ink, area));
    }
    groups
}

pub fn bar(
    ui: &Ui,
    search: &mut Search,
    surface: &mut Surface,
    handwriting: bool,
    commands: &mut Vec<ui::Command>,
) {
    let Some(rect) = surface.rect else { return };
    let found = search.matches(surface.doc.items());
    search.current = search.current.min(found.len().saturating_sub(1));
    let mut go = None;
    let visuals = ui.visuals();
    let frame = Frame::new()
        .fill(visuals.panel_fill)
        .stroke(Stroke::new(1.0, visuals.text_color().gamma_multiply(0.25)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(10, 8));
    let area = egui::Area::new(egui::Id::unique("search")).order(egui::Order::Foreground);
    let area = area.pivot(Align2::RIGHT_TOP).fixed_pos(rect.right_top() + vec2(-14.0, 14.0));
    area.show(ui.ctx(), |ui| {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Default);
        frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                let field = egui::TextEdit::singleline(&mut search.query)
                    .hint_text("Find on the canvas")
                    .desired_width(200.0);
                let field = ui.add(field);
                if std::mem::take(&mut search.focus) {
                    field.request_focus();
                }
                if field.changed() {
                    search.current = 0;
                    go = Some(0);
                }
                let last = found.len().saturating_sub(1);
                let back = if search.current == 0 { last } else { search.current - 1 };
                let next = if search.current >= last { 0 } else { search.current + 1 };
                if field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    go = Some(if ui.input(|i| i.modifiers.shift) { back } else { next });
                    search.focus = true;
                }
                let place = if found.is_empty() { 0 } else { search.current + 1 };
                ui.label(format!("{place} of {}", found.len()));
                if ui::icon_button(ui, icon::CARET_UP, "Previous (Shift+Enter)", false).clicked() {
                    go = Some(back);
                }
                if ui::icon_button(ui, icon::CARET_DOWN, "Next (Enter)", false).clicked() {
                    go = Some(next);
                }
                if ui::icon_button(ui, icon::X, "Close (Esc)", false).clicked() {
                    commands.push(ui::Command::Escape);
                }
            });
            match &search.notes {
                _ if !handwriting => {
                    ui.small("Finds typed text. Handwriting can be read on macOS only.")
                }
                None => ui.small("Reading your handwriting on this Mac"),
                Some(Err(error)) => ui.small(format!("Handwriting could not be read: {error:#}")),
                Some(Ok(_)) => ui.small("Typed text and handwriting"),
            };
        });
    });
    if let Some(index) = go {
        search.current = index;
        if let Some(area) = search.matches(surface.doc.items()).get(index) {
            let middle = area.min.lerp(area.max, 0.5);
            let zoom = surface.view.zoom;
            let to = rect.center();
            surface.view.offset = Point::new(to.x - middle.x * zoom, to.y - middle.y * zoom);
            ui.ctx().request_repaint();
        }
    }
    let painter = ui.painter_at(rect);
    for (index, area) in search.matches(surface.doc.items()).iter().enumerate() {
        let (a, b) = (surface.view.to_screen(area.min), surface.view.to_screen(area.max));
        let mark = Rect::from_min_max(pos2(a.x, a.y), pos2(b.x, b.y)).expand(5.0);
        if index == search.current {
            painter.rect_filled(mark, 4.0, ui::ACCENT.gamma_multiply(0.18));
        }
        let width = if index == search.current { 2.5 } else { 1.0 };
        painter.rect_stroke(mark, 4.0, (width, ui::ACCENT), egui::StrokeKind::Outside);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use track_core::StrokePoint;

    fn stroke(x: f32) -> Arc<Item> {
        let points = [x, x + 20.0].map(|x| StrokePoint { pos: Point::new(x, 0.0), width: 1.0 });
        Arc::new(Item { kind: Kind::Freehand(points.into()), color: [9, 9, 9, 255], width: 4.0 })
    }

    #[test]
    fn near_strokes_are_read_together() {
        let groups = groups(&[stroke(0.0), stroke(140.0), stroke(70.0), stroke(900.0)]);
        let mut sizes: Vec<_> = groups.iter().map(|g| g.0.len()).collect();
        sizes.sort_unstable();
        assert_eq!(sizes, [1, 3]);
    }

    #[test]
    fn finds_typed_and_written_words() {
        let area = Bounds { min: Point::new(0.0, 50.0), max: Point::new(9.0, 60.0) };
        let note = Note { texts: vec!["Lo gin".into(), "Logm".into()], area };
        let mut search = Search { notes: Some(Ok(vec![note])), ..Search::open(0) };
        let kind = Kind::Text { pos: Point::default(), text: "Login page".into(), size: 20.0 };
        let items = [Arc::new(Item { kind, color: [0; 4], width: 1.0 })];
        assert!(search.matches(&items).is_empty());
        search.query = "LOGIN".into();
        assert_eq!(search.matches(&items).len(), 2);
        search.query = "logout".into();
        assert!(search.matches(&items).is_empty());
    }
}
