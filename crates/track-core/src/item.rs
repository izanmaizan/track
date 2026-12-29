use serde::{Deserialize, Serialize};

use crate::{Bounds, Point};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StrokePoint {
    pub pos: Point,
    pub width: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shape {
    Line,
    Arrow,
    Rectangle,
    Ellipse,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    Freehand(Vec<StrokePoint>),
    Shape { shape: Shape, from: Point, to: Point },
    Text { pos: Point, text: String, size: f32 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub kind: Kind,
    pub color: [u8; 4],
    pub width: f32,
}

pub(crate) struct Polyline {
    pub points: Vec<(Point, f32)>,
    pub closed: bool,
}

impl Item {
    pub(crate) fn outline(&self, tolerance: f32) -> Vec<Polyline> {
        let line = |points: &[Point], closed| Polyline {
            points: points.iter().map(|&p| (p, self.width)).collect(),
            closed,
        };
        match &self.kind {
            Kind::Freehand(points) => {
                vec![Polyline { points: smooth(points, self.width, tolerance), closed: false }]
            }
            &Kind::Shape { shape, from, to } => match shape {
                Shape::Line => vec![line(&[from, to], false)],
                Shape::Arrow => {
                    let len = from.distance(to);
                    let head = (self.width * 4.0).max(12.0).min(len);
                    let angle = (to.y - from.y).atan2(to.x - from.x);
                    let barb = |side: f32| {
                        let a = angle + side * 0.5;
                        Point::new(to.x - head * a.cos(), to.y - head * a.sin())
                    };
                    vec![line(&[from, to], false), line(&[barb(1.0), to, barb(-1.0)], false)]
                }
                Shape::Rectangle => {
                    vec![line(
                        &[from, Point::new(to.x, from.y), to, Point::new(from.x, to.y)],
                        true,
                    )]
                }
                Shape::Ellipse => {
                    let c = from.lerp(to, 0.5);
                    let (rx, ry) = ((to.x - from.x).abs() / 2.0, (to.y - from.y).abs() / 2.0);
                    let n =
                        (rx.max(ry) * 5.0 / tolerance).sqrt().ceil().clamp(16.0, 512.0) as usize;
                    let points: Vec<_> = (0..n)
                        .map(|i| {
                            let a = i as f32 / n as f32 * std::f32::consts::TAU;
                            Point::new(c.x + rx * a.cos(), c.y + ry * a.sin())
                        })
                        .collect();
                    vec![line(&points, true)]
                }
            },
            Kind::Text { .. } => Vec::new(),
        }
    }

    pub fn bounds(&self) -> Bounds {
        let points = |points: &[Point]| {
            Bounds::from_points(points.iter().copied())
                .unwrap_or(Bounds { min: Point::default(), max: Point::default() })
        };
        match &self.kind {
            Kind::Freehand(p) => {
                let widest = p.iter().fold(1.0_f32, |w, p| w.max(p.width));
                Bounds::from_points(p.iter().map(|p| p.pos))
                    .unwrap_or(points(&[]))
                    .expand(self.width * widest / 2.0)
            }
            Kind::Shape { shape: Shape::Arrow, from, to } => {
                points(&[*from, *to]).expand((self.width * 4.0).max(12.0))
            }
            Kind::Shape { from, to, .. } => points(&[*from, *to]).expand(self.width),
            Kind::Text { pos, text, size } => {
                let columns = text.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f32;
                let rows = text.lines().count().max(1) as f32;
                points(&[*pos, Point::new(pos.x + columns * size * 0.6, pos.y + rows * size * 1.2)])
            }
        }
    }

    pub fn hit(&self, p: Point, radius: f32) -> bool {
        if !self.bounds().expand(radius).contains(p) {
            return false;
        }
        if matches!(self.kind, Kind::Text { .. }) {
            return true;
        }
        self.outline(0.5).iter().any(|line| {
            let pts = &line.points;
            let near = |a: (Point, f32), b: (Point, f32)| {
                p.distance_to_segment(a.0, b.0) <= radius + a.1.max(b.1) / 2.0
            };
            pts.len() == 1 && near(pts[0], pts[0])
                || pts.windows(2).any(|w| near(w[0], w[1]))
                || line.closed && near(pts[pts.len() - 1], pts[0])
        })
    }

    pub fn translated(&self, dx: f32, dy: f32) -> Self {
        let shift = |p: Point| Point::new(p.x + dx, p.y + dy);
        let mut item = self.clone();
        match &mut item.kind {
            Kind::Freehand(points) => points.iter_mut().for_each(|p| p.pos = shift(p.pos)),
            Kind::Shape { from, to, .. } => (*from, *to) = (shift(*from), shift(*to)),
            Kind::Text { pos, .. } => *pos = shift(*pos),
        }
        item
    }
}

fn smooth(points: &[StrokePoint], width: f32, tolerance: f32) -> Vec<(Point, f32)> {
    let Some(first) = points.first() else { return Vec::new() };
    let mid = |a: StrokePoint, b: StrokePoint| (a.pos.lerp(b.pos, 0.5), (a.width + b.width) / 2.0);
    let mut out = vec![(first.pos, first.width * width)];
    let mut from = (first.pos, first.width);
    for w in points.windows(2).skip(1) {
        let (ctrl, to) = (w[0], mid(w[0], w[1]));
        let bend =
            Point::new(from.0.x - 2.0 * ctrl.pos.x + to.0.x, from.0.y - 2.0 * ctrl.pos.y + to.0.y);
        let steps = (bend.x.hypot(bend.y) / (4.0 * tolerance)).sqrt().ceil().clamp(1.0, 32.0);
        for i in 1..=steps as usize {
            let t = i as f32 / steps;
            let p = from.0.lerp(ctrl.pos, t).lerp(ctrl.pos.lerp(to.0, t), t);
            out.push((p, (from.1 + (to.1 - from.1) * t) * width));
        }
        from = to;
    }
    if let [_, .., last] = points {
        out.push((last.pos, last.width * width));
    }
    simplify(&out, tolerance / 2.0)
}

fn simplify(points: &[(Point, f32)], tolerance: f32) -> Vec<(Point, f32)> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    let mut stack = vec![(0, points.len() - 1)];
    while let Some((lo, hi)) = stack.pop() {
        let (a, b) = (points[lo], points[hi]);
        let length = a.0.distance(b.0);
        let worst = (lo + 1..hi)
            .map(|i| {
                let (p, w) = points[i];
                let t = if length > 0.0 { (a.0.distance(p) / length).min(1.0) } else { 0.0 };
                let width_error = (w - (a.1 + (b.1 - a.1) * t)).abs() / 2.0;
                (i, p.distance_to_segment(a.0, b.0).max(width_error))
            })
            .max_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((i, error)) = worst
            && error > tolerance
        {
            keep[i] = true;
            stack.push((lo, i));
            stack.push((i, hi));
        }
    }
    points.iter().zip(keep).filter_map(|(p, k)| k.then_some(*p)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stroke(points: &[(f32, f32)]) -> Item {
        let points = points
            .iter()
            .map(|&(x, y)| StrokePoint { pos: Point::new(x, y), width: 1.0 })
            .collect();
        Item { kind: Kind::Freehand(points), color: [255, 0, 0, 255], width: 4.0 }
    }

    #[test]
    fn curve_keeps_its_ends_and_straight_lines_collapse() {
        let line = stroke(&[(0.0, 0.0), (5.0, 0.0), (10.0, 0.0), (15.0, 0.0), (20.0, 0.0)]);
        let points = &line.outline(0.1)[0].points;
        assert_eq!(points.len(), 2);
        assert_eq!(points[1].0, Point::new(20.0, 0.0));
        let corner = stroke(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)]);
        assert!(corner.outline(0.1)[0].points.len() > 3);
    }

    #[test]
    fn hit_testing_follows_the_ink() {
        let dot = stroke(&[(5.0, 5.0)]);
        assert!(dot.hit(Point::new(6.0, 5.0), 0.0));
        assert!(!dot.hit(Point::new(9.0, 5.0), 0.0));
        let rect = Item {
            kind: Kind::Shape {
                shape: Shape::Rectangle,
                from: Point::new(100.0, 100.0),
                to: Point::new(0.0, 0.0),
            },
            ..dot
        };
        assert!(rect.hit(Point::new(0.0, 50.0), 1.0), "the closing edge counts");
        assert!(!rect.hit(Point::new(50.0, 50.0), 1.0));
        assert!(rect.translated(50.0, 0.0).hit(Point::new(50.0, 50.0), 1.0));
    }
}
