use egui::{Color32, Id, Pos2, Rect, Sense, Ui, Vec2, pos2, vec2};

const MIN_WIDTH: f32 = 240.0;

pub fn fit(screen: Rect, aspect: f32) -> Rect {
    let width = screen.width().min(screen.height() * aspect);
    Rect::from_center_size(screen.center(), vec2(width, width / aspect))
}

pub fn restore(saved: Option<[f32; 3]>, screen: Rect, aspect: f32) -> Rect {
    let largest = fit(screen, aspect);
    let Some([x, y, width]) = saved else { return largest };
    let width = width.clamp(MIN_WIDTH.min(largest.width()), largest.width());
    keep_inside(Rect::from_min_size(pos2(x, y), vec2(width, width / aspect)), screen)
}

pub fn place(area: Rect, finger: Pos2) -> Pos2 {
    area.lerp_inside(finger.to_vec2())
}

fn keep_inside(area: Rect, screen: Rect) -> Rect {
    let min = area.min.max(screen.min).min(screen.max - area.size());
    Rect::from_min_size(min, area.size())
}

fn resize(fixed: Pos2, corner: Pos2, to: Pos2, screen: Rect, aspect: f32) -> Rect {
    let toward = |from: f32, to: f32| if to < from { -1.0 } else { 1.0 };
    let (sx, sy) = (toward(fixed.x, corner.x), toward(fixed.y, corner.y));
    let room_x = if sx < 0.0 { fixed.x - screen.left() } else { screen.right() - fixed.x };
    let room_y = if sy < 0.0 { fixed.y - screen.top() } else { screen.bottom() - fixed.y };
    let most = room_x.min(room_y * aspect);
    let width = ((to.x - fixed.x) * sx).max((to.y - fixed.y) * sy * aspect);
    let width = width.max(MIN_WIDTH).min(most);
    Rect::from_two_pos(fixed, fixed + vec2(width * sx, width / aspect * sy))
}

pub fn editor(ui: &mut Ui, saved: &mut Option<[f32; 3]>, aspect: f32, accent: Color32) -> bool {
    let screen = ui.max_rect();
    let mut area = restore(*saved, screen, aspect);
    let before = area;

    let body = ui.interact(area, Id::unique("area"), Sense::drag());
    if body.dragged() {
        area = keep_inside(area.translate(body.drag_delta()), screen);
    }
    body.on_hover_cursor(egui::CursorIcon::Move);
    for (corner, fixed, cursor) in [
        (before.left_top(), before.right_bottom(), egui::CursorIcon::ResizeNwSe),
        (before.right_bottom(), before.left_top(), egui::CursorIcon::ResizeNwSe),
        (before.right_top(), before.left_bottom(), egui::CursorIcon::ResizeNeSw),
        (before.left_bottom(), before.right_top(), egui::CursorIcon::ResizeNeSw),
    ] {
        let id = Id::unique(("area corner", corner.x < fixed.x, corner.y < fixed.y));
        let grip = ui
            .interact(Rect::from_center_size(corner, Vec2::splat(44.0)), id, Sense::drag())
            .on_hover_cursor(cursor);
        if let (true, Some(to)) = (grip.dragged(), ui.input(|i| i.pointer.latest_pos())) {
            area = resize(fixed, corner, to, screen, aspect);
        }
    }
    if area != before {
        *saved = Some([area.left(), area.top(), area.width()]);
    }

    let shade = Color32::from_black_alpha(120);
    for rect in [
        Rect::from_min_max(screen.min, pos2(screen.right(), area.top())),
        Rect::from_min_max(pos2(screen.left(), area.bottom()), screen.max),
        Rect::from_min_max(pos2(screen.left(), area.top()), area.left_bottom()),
        Rect::from_min_max(area.right_top(), pos2(screen.right(), area.bottom())),
    ] {
        ui.painter().rect_filled(rect, 0.0, shade);
    }
    outline(ui, area, accent);
    for corner in [area.left_top(), area.right_top(), area.left_bottom(), area.right_bottom()] {
        let inside = corner + (area.center() - corner).normalized() * 9.0;
        ui.painter().circle(inside, 8.0, Color32::WHITE, (2.0, accent));
    }

    let button = Rect::from_center_size(area.center_bottom() - vec2(0.0, 52.0), vec2(150.0, 44.0));
    let text = egui::RichText::new("Start").size(18.0).color(Color32::WHITE);
    ui.put(button, egui::Button::new(text).fill(accent).corner_radius(8)).clicked()
}

pub fn outline(ui: &Ui, area: Rect, accent: Color32) {
    ui.painter().rect_stroke(area, 0.0, (3.0, accent), egui::StrokeKind::Inside);
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(1470.0, 956.0) };
    const ASPECT: f32 = 1.646;

    fn check(area: Rect) {
        assert!((area.aspect_ratio() - ASPECT).abs() < 0.01, "{area:?}");
        assert!(SCREEN.expand(0.01).contains_rect(area), "{area:?}");
    }

    #[test]
    fn corners_match_and_circles_stay_round() {
        let area = restore(Some([100.0, 50.0, 800.0]), SCREEN, ASPECT);
        assert_eq!(place(area, pos2(0.0, 0.0)), area.left_top());
        assert_eq!(place(area, pos2(1.0, 0.0)), area.right_top());
        assert_eq!(place(area, pos2(0.0, 1.0)), area.left_bottom());
        let (w, h) = (160.0, 160.0 / ASPECT);
        let center = place(area, pos2(30.0 / w, 0.5));
        assert!(center.x < area.center().x && (center.y - area.center().y).abs() < 0.01);
        for i in 0..12 {
            let (sin, cos) = (i as f32 * 0.5).sin_cos();
            let on = place(area, pos2((30.0 + 20.0 * cos) / w, 0.5 + 20.0 * sin / h));
            assert!((on.distance(center) - 100.0).abs() < 0.1, "{}", on.distance(center));
        }
    }

    #[test]
    fn areas_keep_the_trackpad_shape_and_stay_on_screen() {
        assert_eq!(fit(SCREEN, ASPECT).width(), 1470.0);
        check(fit(SCREEN, ASPECT));
        for saved in [[-500.0, 9000.0, 400.0], [0.0, 0.0, 1e9], [1400.0, 900.0, 1.0]] {
            check(restore(Some(saved), SCREEN, ASPECT));
        }
        let start = restore(Some([300.0, 200.0, 600.0]), SCREEN, ASPECT);
        for to in [pos2(5000.0, 5000.0), pos2(-50.0, -50.0), pos2(800.0, 400.0)] {
            let area = resize(start.min, start.max, to, SCREEN, ASPECT);
            check(area);
            assert_eq!(area.min, start.min, "the opposite corner stays");
            let area = resize(start.max, start.min, to, SCREEN, ASPECT);
            check(area);
            assert!((area.max - start.max).length() < 0.01);
        }
    }

    fn drag(saved: &mut Option<[f32; 3]>, path: &[Pos2]) -> bool {
        let ctx = egui::Context::default();
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let (first, last) = (path[0], path[path.len() - 1]);
        let mut events = vec![egui::Event::PointerMoved(first); 2];
        events.push(button(first, true));
        events.extend(path[1..].iter().map(|p| egui::Event::PointerMoved(*p)));
        events.push(button(last, false));
        let mut started = false;
        for (i, event) in events.into_iter().enumerate() {
            let input = egui::RawInput {
                screen_rect: Some(SCREEN),
                time: Some(i as f64 / 60.0),
                events: vec![event],
                ..Default::default()
            };
            let output = ctx.run_ui(input, |ui| {
                ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
                started |= editor(ui, saved, ASPECT, Color32::RED);
            });
            output.drop_without_applying_deltas();
        }
        started
    }

    #[test]
    fn the_editor_resizes_moves_and_starts() {
        let mut saved = None;
        let corner = fit(SCREEN, ASPECT).max - vec2(4.0, 4.0);
        assert!(!drag(&mut saved, &[corner, pos2(1200.0, 700.0), pos2(900.0, 560.0)]));
        let area = restore(saved, SCREEN, ASPECT);
        assert!((area.right() - 900.0).abs() < 30.0, "{area:?}");

        let to = area.min + vec2(200.0, 230.0);
        drag(&mut saved, &[area.min + vec2(100.0, 100.0), area.min + vec2(150.0, 150.0), to]);
        let moved = restore(saved, SCREEN, ASPECT);
        assert!((moved.width() - area.width()).abs() < 0.1);
        assert!(moved.left() > area.left() + 80.0 && moved.top() > area.top() + 100.0, "{moved:?}");

        assert!(drag(&mut saved, &[moved.center_bottom() - vec2(0.0, 52.0)]));
    }
}
