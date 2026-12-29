use i_triangle::float::triangulatable::Triangulatable;
use lyon_tessellation::{
    BuffersBuilder, LineCap, LineJoin, StrokeOptions, StrokeTessellator, StrokeVertex,
    VertexBuffers,
    math::point,
    path::builder::{Build, PathBuilder},
};

use crate::{Item, Point, item::Polyline};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub vertices: Vec<Point>,
    pub indices: Vec<u32>,
}

pub fn tessellate(item: &Item, tolerance: f32) -> Mesh {
    let lines = item.outline(tolerance);
    if item.color[3] < 255 || lines.iter().any(|l| l.points.len() == 1) {
        return union(&lines, tolerance);
    }
    let mut buffers = VertexBuffers::<Point, u32>::new();
    let mut tessellator = StrokeTessellator::new();
    let options = StrokeOptions::tolerance(tolerance)
        .with_line_cap(LineCap::Round)
        .with_line_join(LineJoin::Round)
        .with_variable_line_width(0);
    for line in &lines {
        let mut out = BuffersBuilder::new(&mut buffers, |v: StrokeVertex| {
            let p = v.position();
            Point::new(p.x, p.y)
        });
        let mut builder = tessellator.builder_with_attributes(1, &options, &mut out);
        let mut points = line.points.iter();
        let Some((p, w)) = points.next() else { continue };
        builder.begin(point(p.x, p.y), &[*w]);
        for (p, w) in points {
            builder.line_to(point(p.x, p.y), &[*w]);
        }
        builder.end(line.closed);
        if let Err(error) = builder.build() {
            debug_assert!(false, "stroke tessellation failed: {error}");
        }
    }
    Mesh { vertices: buffers.vertices, indices: buffers.indices }
}

fn union(lines: &[Polyline], tolerance: f32) -> Mesh {
    let mut contours = Vec::new();
    for line in lines {
        let pts = &line.points;
        if let [only] = pts[..] {
            contours.push(capsule(only, only, tolerance));
        }
        contours.extend(pts.windows(2).map(|w| capsule(w[0], w[1], tolerance)));
        if line.closed {
            contours.push(capsule(pts[pts.len() - 1], pts[0], tolerance));
        }
    }
    let mesh = contours.triangulate().to_triangulation::<u32>();
    Mesh {
        vertices: mesh.points.into_iter().map(|[x, y]| Point::new(x, y)).collect(),
        indices: mesh.indices,
    }
}

fn capsule(a: (Point, f32), b: (Point, f32), tolerance: f32) -> Vec<[f32; 2]> {
    let angle = (b.0.y - a.0.y).atan2(b.0.x - a.0.x);
    let radius = a.1.max(b.1) / 2.0;
    let steps = (radius * 1.25 / tolerance).sqrt().ceil().clamp(4.0, 32.0) as usize;
    let half = std::f32::consts::FRAC_PI_2;
    let arc = |(c, width): (Point, f32), start: f32| {
        (0..=steps).map(move |i| {
            let t = start + std::f32::consts::PI * i as f32 / steps as f32;
            [c.x + width / 2.0 * t.cos(), c.y + width / 2.0 * t.sin()]
        })
    };
    arc(b, angle - half).chain(arc(a, angle + half)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Kind, Shape, StrokePoint};

    fn area(mesh: &Mesh) -> f32 {
        mesh.indices
            .chunks(3)
            .map(|t| {
                let [a, b, c] = [0, 1, 2].map(|i| mesh.vertices[t[i] as usize]);
                ((b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y)).abs() / 2.0
            })
            .sum()
    }

    fn freehand(points: Vec<StrokePoint>, alpha: u8) -> Item {
        Item { kind: Kind::Freehand(points), color: [0, 0, 0, alpha], width: 10.0 }
    }

    #[test]
    fn a_tap_draws_a_dot() {
        for alpha in [255, 100] {
            let dot = freehand(vec![StrokePoint { pos: Point::new(3.0, 3.0), width: 1.0 }], alpha);
            let area = area(&tessellate(&dot, 0.05));
            assert!((area - 78.5).abs() < 3.0, "alpha {alpha}: {area}");
        }
    }

    #[test]
    fn translucent_ink_does_not_overlap_itself() {
        let there_and_back =
            [0.0, 100.0, 0.0].map(|x| StrokePoint { pos: Point::new(x, 0.0), width: 1.0 }).to_vec();
        let area = area(&tessellate(&freehand(there_and_back, 128), 0.05));
        assert!((area - 745.0).abs() < 5.0, "{area}");
    }

    #[test]
    fn long_scribbles_stay_finite_and_fast() {
        let scribble: Vec<_> = (0..3000)
            .map(|i| {
                let t = i as f32 * 0.05;
                StrokePoint {
                    pos: Point::new(
                        300.0 + 200.0 * (t * 1.3).sin(),
                        300.0 + 200.0 * (t * 0.7).cos(),
                    ),
                    width: 1.0 + 0.3 * t.sin(),
                }
            })
            .collect();
        for (alpha, len) in [(255, 300), (90, 300), (255, 3000), (90, 3000)] {
            let item = freehand(scribble[..len].to_vec(), alpha);
            let start = std::time::Instant::now();
            let mesh = tessellate(&item, 0.075);
            let (n, time) = (mesh.vertices.len(), start.elapsed());
            println!("alpha {alpha}, {len} samples: {n} vertices in {time:?}");
            assert!(time.as_secs() < 5, "{time:?}");
            assert!(!mesh.indices.is_empty());
            assert!(mesh.vertices.iter().all(|p| p.x.is_finite() && p.y.is_finite()));
        }
    }

    #[test]
    fn every_shape_produces_triangles() {
        for shape in [Shape::Line, Shape::Arrow, Shape::Rectangle, Shape::Ellipse] {
            for alpha in [255, 90] {
                let (from, to) = (Point::new(0.0, 0.0), Point::new(80.0, 40.0));
                let kind = Kind::Shape { shape, from, to };
                let item = Item { kind, color: [0, 0, 0, alpha], width: 3.0 };
                assert!(area(&tessellate(&item, 0.1)) > 200.0, "{shape:?}");
            }
        }
    }
}
