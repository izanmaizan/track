use std::{collections::HashMap, sync::Arc};

use egui::{Color32, Event, FontId, PointerButton, Pos2, Rect, Sense, Ui, epaint, pos2, vec2};
use track_core::{
    Bounds, Document, InputSource, Item, Kind, Mesh, Point, PointerPhase, PointerSample, Smoother,
    StrokePoint, Viewport, pressure_to_width, tessellate,
};

use crate::settings::{Background, Settings, Tool};

enum Gesture {
    Stroke { item: Item, smoother: Smoother, last_raw: Point },
    Shape(Item),
    Erase { last: Point },
    Move { index: usize, original: Arc<Item>, from: Point },
}

#[derive(Default)]
pub struct Surface {
    pub doc: Document,
    pub view: Viewport,
    pub dirty: bool,
    pub rect: Option<Rect>,
    gesture: Option<Gesture>,
    selected: Option<usize>,
    editing: Option<(Point, String)>,
    meshes: HashMap<*const Item, CachedMesh>,
}

struct CachedMesh {
    _item: Arc<Item>,
    detail: i32,
    mesh: Mesh,
}

const TEXT_COLUMN: f32 = 600.0;

fn point(p: Pos2) -> Point {
    Point::new(p.x, p.y)
}

fn pos(p: Point) -> Pos2 {
    pos2(p.x, p.y)
}

impl Surface {
    pub fn is_editing_text(&self) -> bool {
        self.editing.is_some()
    }

    pub fn sample(&mut self, sample: PointerSample, settings: &Settings) {
        let world = self.view.to_world(sample.pos);
        match sample.phase {
            PointerPhase::Started => self.start(world, sample, settings),
            PointerPhase::Moved => self.advance(world, sample, settings),
            PointerPhase::Ended => {
                self.advance(world, sample, settings);
                self.finish();
            }
            PointerPhase::Cancelled => self.cancel(),
        }
    }

    fn start(&mut self, world: Point, sample: PointerSample, settings: &Settings) {
        self.finish();
        if self.editing.is_some() {
            self.commit_text(settings);
            return;
        }
        let brush = settings.brush();
        let item = |kind| Item { kind, color: brush.rgba(), width: brush.width / self.view.zoom };
        self.gesture = match settings.tool {
            Tool::Pen | Tool::Highlighter => {
                let first = StrokePoint { pos: world, width: stroke_width(&sample, settings) };
                Some(Gesture::Stroke {
                    item: item(Kind::Freehand(vec![first])),
                    smoother: Smoother::new(world, settings.smoothing),
                    last_raw: world,
                })
            }
            Tool::Shape(shape) => {
                Some(Gesture::Shape(item(Kind::Shape { shape, from: world, to: world })))
            }
            Tool::Eraser => {
                self.doc.begin();
                self.doc.erase_at(world, self.eraser_radius(settings));
                Some(Gesture::Erase { last: world })
            }
            Tool::Select => {
                self.selected = self.doc.hit(world, 4.0 / self.view.zoom);
                self.selected.map(|index| {
                    self.doc.begin();
                    Gesture::Move { index, original: self.doc.items()[index].clone(), from: world }
                })
            }
            Tool::Text => {
                self.editing = Some((world, String::new()));
                None
            }
        };
    }

    fn eraser_radius(&self, settings: &Settings) -> f32 {
        settings.eraser_width / 2.0 / self.view.zoom
    }

    fn advance(&mut self, world: Point, sample: PointerSample, settings: &Settings) {
        let zoom = self.view.zoom;
        let radius = self.eraser_radius(settings);
        match &mut self.gesture {
            Some(Gesture::Stroke { item, smoother, last_raw }) => {
                let ended = sample.phase == PointerPhase::Ended;
                let Kind::Freehand(points) = &mut item.kind else { return };
                if ended {
                    if points.last().is_some_and(|p| p.pos.distance(world) > 0.5 / zoom) {
                        let width = points.last().map_or(1.0, |p| p.width);
                        points.push(StrokePoint { pos: world, width });
                    }
                } else if last_raw.distance(world) > 0.5 / zoom {
                    *last_raw = world;
                    let width = stroke_width(&sample, settings);
                    points.push(StrokePoint { pos: smoother.push(world), width });
                }
            }
            Some(Gesture::Shape(item)) => {
                if let Kind::Shape { to, .. } = &mut item.kind {
                    *to = world;
                }
            }
            Some(Gesture::Erase { last }) => {
                let steps = (last.distance(world) / radius).ceil().clamp(1.0, 200.0);
                for i in 1..=steps as usize {
                    self.doc.erase_at(last.lerp(world, i as f32 / steps), radius);
                }
                *last = world;
            }
            Some(Gesture::Move { index, original, from }) => {
                let (dx, dy) = (world.x - from.x, world.y - from.y);
                if (dx, dy) != (0.0, 0.0) {
                    self.doc.replace(*index, original.translated(dx, dy));
                }
            }
            None => {}
        }
    }

    pub fn finish(&mut self) {
        match self.gesture.take() {
            Some(Gesture::Stroke { item, .. }) => {
                self.doc.add(item);
                self.dirty = true;
            }
            Some(Gesture::Shape(item)) => {
                if matches!(item.kind, Kind::Shape { from, to, .. } if from != to) {
                    self.doc.add(item);
                    self.dirty = true;
                }
            }
            Some(Gesture::Erase { .. }) => {
                self.selected = None;
                self.dirty |= self.doc.commit();
            }
            Some(Gesture::Move { .. }) => self.dirty |= self.doc.commit(),
            None => {}
        }
    }

    pub fn cancel(&mut self) {
        self.gesture = None;
        self.doc.cancel();
    }

    pub fn commit_text(&mut self, settings: &Settings) {
        let Some((pos, text)) = self.editing.take() else { return };
        if !text.trim().is_empty() {
            let size = settings.text_size / self.view.zoom;
            let kind = Kind::Text { pos, text, size };
            self.doc.add(Item { kind, color: settings.brush().rgba(), width: 1.0 });
            self.dirty = true;
        }
    }

    pub fn insert(&mut self, items: Vec<Item>, instead_of: &[Arc<Item>]) {
        if matches!(self.gesture, Some(Gesture::Erase { .. } | Gesture::Move { .. })) {
            self.finish();
        }
        if !instead_of.is_empty() {
            self.selected = None;
        }
        self.doc.exchange(instead_of, items);
        self.dirty = true;
    }

    pub fn visible(&self) -> Option<Bounds> {
        let rect = self.rect?;
        Some(Bounds {
            min: self.view.to_world(point(rect.min)),
            max: self.view.to_world(point(rect.max)),
        })
    }

    pub fn dictate(&mut self, text: &str, settings: &Settings) {
        let text = wrap(text, (TEXT_COLUMN * 2.0 / settings.text_size).max(8.0) as usize);
        if let Some((_, editing)) = &mut self.editing {
            *editing = text;
        } else if let Some(area) = self.visible() {
            let size = settings.text_size / self.view.zoom;
            let mut at = area.min.lerp(area.max, 0.15);
            while self.doc.hit(at, size).is_some() && at.y + size * 2.0 < area.max.y {
                at.y += size;
            }
            self.editing = Some((at, text));
        }
    }

    pub fn edit(&mut self, edit: impl FnOnce(&mut Document)) {
        self.cancel();
        self.selected = None;
        edit(&mut self.doc);
        self.dirty = true;
    }

    pub fn delete_selected(&mut self) {
        if let Some(index) = self.selected {
            self.edit(|doc| doc.remove(index));
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        settings: &Settings,
        pointer: bool,
        pressure: Option<f32>,
        paper: Option<Background>,
    ) {
        let (rect, response) =
            ui.allocate_exact_size(ui.available_size(), Sense::CLICK | Sense::DRAG);
        self.rect = Some(rect);
        if pointer || self.is_editing_text() {
            self.pointer_input(ui, &response, settings, pressure);
        }
        if let Some(background) = paper {
            if response.contains_pointer() {
                let (scroll, zoom, at) =
                    ui.input(|i| (i.smooth_scroll_delta(), i.zoom_delta(), i.pointer.hover_pos()));
                self.view.pan(scroll.x, scroll.y);
                if let Some(at) = at
                    && zoom != 1.0
                {
                    self.view.zoom_at(point(at), zoom);
                }
            }
            self.paint_background(ui, rect, background);
        }
        self.paint(ui, rect);
        self.text_editor(ui, settings);
        if pointer && response.contains_pointer() {
            self.paint_cursor(ui, settings);
        } else if settings.finger_drawing && !self.is_editing_text() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::None);
        }
    }

    fn pointer_input(
        &mut self,
        ui: &Ui,
        response: &egui::Response,
        settings: &Settings,
        pressure: Option<f32>,
    ) {
        let events = ui.input(|i| i.events.clone());
        for event in events {
            let (at, phase) = match event {
                Event::PointerButton { pos, button: PointerButton::Primary, pressed, .. } => {
                    if pressed && !response.contains_pointer() {
                        continue;
                    }
                    (pos, if pressed { PointerPhase::Started } else { PointerPhase::Ended })
                }
                Event::PointerMoved(pos) if self.gesture.is_some() => (pos, PointerPhase::Moved),
                _ => continue,
            };
            let source = InputSource::Pointer;
            self.sample(PointerSample { pos: point(at), pressure, phase, source }, settings);
        }
    }

    fn paint_background(&self, ui: &Ui, rect: Rect, background: Background) {
        let painter = ui.painter_at(rect);
        let ink = ui.visuals().text_color().gamma_multiply(0.14);
        let mut step = 32.0 * self.view.zoom;
        while step < 16.0 {
            step *= 2.0;
        }
        let lines = |origin: f32, from: f32, to: f32| {
            let first = from + (origin - from).rem_euclid(step);
            (0..).map(move |i| first + i as f32 * step).take_while(move |v| *v < to)
        };
        let xs = lines(self.view.offset.x, rect.left(), rect.right());
        let ys = lines(self.view.offset.y, rect.top(), rect.bottom());
        match background {
            Background::Blank => {}
            Background::Dots => {
                let xs: Vec<_> = xs.collect();
                let mut mesh = egui::Mesh::default();
                for y in ys {
                    for x in &xs {
                        let dot = Rect::from_center_size(pos2(*x, y), vec2(1.5, 1.5));
                        mesh.add_colored_rect(dot, ink.gamma_multiply(2.0));
                    }
                }
                painter.add(mesh);
            }
            Background::Grid | Background::Lines => {
                for y in ys {
                    painter.hline(rect.x_range(), y, (1.0, ink));
                }
                if background == Background::Grid {
                    for x in xs {
                        painter.vline(x, rect.y_range(), (1.0, ink));
                    }
                }
            }
        }
    }

    fn paint(&mut self, ui: &Ui, rect: Rect) {
        let painter = ui.painter_at(rect);
        let visible = Bounds {
            min: self.view.to_world(point(rect.min)),
            max: self.view.to_world(point(rect.max)),
        };
        let detail = self.view.zoom.log2().ceil() as i32;
        let tolerance = 0.15 / 2.0_f32.powi(detail);

        if self.meshes.len() > 2 * self.doc.items().len() + 64 {
            let live: std::collections::HashSet<_> =
                self.doc.items().iter().map(Arc::as_ptr).collect();
            self.meshes.retain(|key, _| live.contains(key));
        }
        for item in self.doc.items() {
            if !item.bounds().intersects(visible) {
                continue;
            }
            if let Kind::Text { .. } = item.kind {
                paint_text(&painter, item, self.view);
                continue;
            }
            let entry = self.meshes.entry(Arc::as_ptr(item));
            let build =
                || CachedMesh { _item: item.clone(), detail, mesh: tessellate(item, tolerance) };
            let cached = entry.or_insert_with(build);
            if cached.detail != detail {
                *cached = build();
            }
            painter.add(to_screen(&cached.mesh, item.color, self.view));
        }
        if let Some(Gesture::Stroke { item, .. } | Gesture::Shape(item)) = &self.gesture {
            painter.add(to_screen(&tessellate(item, tolerance), item.color, self.view));
        }
        if let Some(item) = self.selected.and_then(|i| self.doc.items().get(i)) {
            let b = item.bounds();
            let outline = Rect::from_two_pos(
                pos(self.view.to_screen(b.min)),
                pos(self.view.to_screen(b.max)),
            );
            let stroke = (1.5, ui.visuals().selection.stroke.color);
            painter.rect_stroke(outline.expand(4.0), 3.0, stroke, epaint::StrokeKind::Outside);
        }
    }

    fn text_editor(&mut self, ui: &Ui, settings: &Settings) {
        let Some((at, text)) = &mut self.editing else { return };
        let [r, g, b] = settings.brush().color;
        let id = ui.scope_id().with("text-editor");
        egui::Area::new(id).fixed_pos(pos(self.view.to_screen(*at))).constrain(false).show(
            ui.ctx(),
            |ui| {
                let edit = egui::TextEdit::multiline(text)
                    .id(id.with("field"))
                    .font(FontId::proportional(settings.text_size))
                    .text_color(Color32::from_rgb(r, g, b))
                    .frame(egui::Frame::NONE)
                    .margin(egui::Margin::ZERO)
                    .desired_rows(1)
                    .desired_width(TEXT_COLUMN)
                    .hint_text("Type, then click elsewhere");
                ui.add(edit).request_focus();
            },
        );
    }

    fn paint_cursor(&self, ui: &Ui, settings: &Settings) {
        let Some(at) = ui.input(|i| i.pointer.hover_pos()) else { return };
        let icon = match settings.tool {
            Tool::Select => egui::CursorIcon::Default,
            Tool::Text => egui::CursorIcon::Text,
            Tool::Eraser => {
                let radius = settings.eraser_width / 2.0;
                ui.painter().circle_stroke(at, radius, (2.0, Color32::from_white_alpha(200)));
                ui.painter().circle_stroke(at, radius, (1.0, Color32::from_black_alpha(200)));
                egui::CursorIcon::None
            }
            _ => egui::CursorIcon::Crosshair,
        };
        ui.ctx().set_cursor_icon(icon);
    }
}

fn wrap(text: &str, columns: usize) -> String {
    let mut out = String::with_capacity(text.len());
    let mut column = 0;
    for word in text.split_whitespace() {
        let length = word.chars().count();
        if column > 0 && column + 1 + length > columns {
            out.push('\n');
            column = 0;
        } else if column > 0 {
            out.push(' ');
            column += 1;
        }
        out.push_str(word);
        column += length;
    }
    out
}

fn stroke_width(sample: &PointerSample, settings: &Settings) -> f32 {
    let applies = settings.use_pressure && settings.tool == Tool::Pen;
    pressure_to_width(sample.pressure.filter(|_| applies))
}

fn to_screen(mesh: &Mesh, [r, g, b, a]: [u8; 4], view: Viewport) -> egui::Mesh {
    let color = Color32::from_rgba_unmultiplied(r, g, b, a);
    let vertex =
        |p: &Point| epaint::Vertex { pos: pos(view.to_screen(*p)), uv: epaint::WHITE_UV, color };
    egui::Mesh {
        indices: mesh.indices.clone(),
        vertices: mesh.vertices.iter().map(vertex).collect(),
        ..egui::Mesh::default()
    }
}

fn paint_text(painter: &egui::Painter, item: &Item, view: Viewport) {
    let Kind::Text { pos: at, text, size } = &item.kind else { return };
    let [r, g, b, a] = item.color;
    let size = (size * view.zoom).clamp(1.0, 600.0);
    painter.text(
        pos(view.to_screen(*at)),
        egui::Align2::LEFT_TOP,
        text,
        FontId::proportional(size),
        Color32::from_rgba_unmultiplied(r, g, b, a),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use track_core::Shape;

    fn drag(surface: &mut Surface, settings: &Settings, path: &[(f32, f32)], end: PointerPhase) {
        for (i, &(x, y)) in path.iter().enumerate() {
            let phase = if i == 0 { PointerPhase::Started } else { PointerPhase::Moved };
            let sample = PointerSample {
                pos: Point::new(x, y),
                pressure: None,
                phase,
                source: InputSource::Pointer,
            };
            surface.sample(sample, settings);
            if i + 1 == path.len() {
                surface.sample(PointerSample { phase: end, ..sample }, settings);
            }
        }
    }

    #[test]
    fn synthetic_pointer_draws_moves_erases_and_undoes() {
        let mut settings = Settings::default();
        let mut surface = Surface::default();
        drag(
            &mut surface,
            &settings,
            &[(0.0, 0.0), (50.0, 0.0), (100.0, 0.0)],
            PointerPhase::Ended,
        );
        assert_eq!(surface.doc.items().len(), 1);
        assert!(surface.dirty);
        assert!(surface.doc.hit(Point::new(100.0, 0.0), 1.0).is_some(), "reaches the lift point");

        settings.tool = Tool::Select;
        drag(&mut surface, &settings, &[(50.0, 0.0), (50.0, 200.0)], PointerPhase::Ended);
        assert!(surface.doc.hit(Point::new(50.0, 200.0), 1.0).is_some());

        settings.tool = Tool::Eraser;
        drag(&mut surface, &settings, &[(50.0, 0.0), (50.0, 400.0)], PointerPhase::Ended);
        assert!(surface.doc.is_empty(), "one fast swipe across the line erases it");
        surface.edit(Document::undo);
        surface.edit(Document::undo);
        assert!(surface.doc.hit(Point::new(50.0, 0.0), 1.0).is_some(), "back where it was drawn");
    }

    #[test]
    fn cancelled_and_empty_gestures_leave_nothing() {
        let mut settings = Settings::default();
        let mut surface = Surface::default();
        drag(&mut surface, &settings, &[(0.0, 0.0), (9.0, 9.0)], PointerPhase::Cancelled);
        settings.tool = Tool::Shape(Shape::Rectangle);
        drag(&mut surface, &settings, &[(5.0, 5.0)], PointerPhase::Ended);
        assert!(surface.doc.is_empty());
        assert!(!surface.doc.can_undo());
    }

    #[test]
    fn dictated_text_is_wrapped_and_avoids_earlier_text() {
        let settings = Settings::default();
        let rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0)));
        let mut surface = Surface { rect, ..Surface::default() };
        for _ in 0..2 {
            surface.dictate("hello", &settings);
            surface.dictate(&"hello there ".repeat(8), &settings);
            surface.commit_text(&settings);
        }
        let [first, second] = surface.doc.items() else { panic!("two texts expected") };
        let Kind::Text { text, .. } = &first.kind else { panic!("text expected") };
        assert_eq!(text.lines().count(), 2);
        assert!(!first.bounds().intersects(second.bounds()));
    }

    #[test]
    fn inserted_items_do_not_interrupt_a_stroke() {
        let settings = Settings::default();
        let mut surface = Surface::default();
        let sample = |x, phase| PointerSample {
            pos: Point::new(x, 0.0),
            pressure: None,
            phase,
            source: InputSource::Pointer,
        };
        surface.sample(sample(0.0, PointerPhase::Started), &settings);
        let kind = Kind::Text { pos: Point::default(), text: "AI".into(), size: 20.0 };
        surface.insert(vec![Item { kind, color: [0, 0, 0, 255], width: 1.0 }], &[]);
        surface.sample(sample(90.0, PointerPhase::Ended), &settings);
        assert_eq!(surface.doc.items().len(), 2);
        assert!(matches!(surface.doc.items()[1].kind, Kind::Freehand(_)));
    }

    #[test]
    fn drawing_follows_the_view_when_zoomed() {
        let mut surface = Surface::default();
        surface.view.zoom_at(Point::default(), 4.0);
        let path = [(0.0, 0.0), (400.0, 0.0)];
        drag(&mut surface, &Settings::default(), &path, PointerPhase::Ended);
        assert!(surface.doc.hit(Point::new(100.0, 0.0), 0.1).is_some());
        assert_eq!(surface.doc.items()[0].width, 1.0, "4 pt on screen at 4x");
    }
}
