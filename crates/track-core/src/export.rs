use std::{fmt::Write, sync::Arc};

use resvg::{tiny_skia, usvg};

use crate::{Bounds, Item, Kind};

const MAX_PNG_SIDE: f32 = 8192.0;

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("could not build the vector image: {0}")]
    Svg(#[from] usvg::Error),
    #[error("could not create a {0}x{1} image")]
    Size(u32, u32),
    #[error("could not encode the PNG: {0}")]
    Png(String),
    #[error("could not build the PDF: {0}")]
    Pdf(String),
}

pub fn to_svg(items: &[Arc<Item>], view: Bounds) -> String {
    let (w, h) = (view.width().max(1.0), view.height().max(1.0));
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="{} {} {w} {h}">"#,
        view.min.x, view.min.y
    );
    for item in items {
        write_item(&mut svg, item);
    }
    svg.push_str("</svg>");
    svg
}

fn write_item(svg: &mut String, item: &Item) {
    let [r, g, b, a] = item.color;
    let (color, opacity) = (format!("#{r:02x}{g:02x}{b:02x}"), f32::from(a) / 255.0);
    if let Kind::Text { pos, text, size } = &item.kind {
        for (i, line) in text.lines().enumerate() {
            let y = pos.y + size * (0.93 + 1.15 * i as f32);
            let _ = write!(
                svg,
                r#"<text x="{}" y="{y}" font-size="{size}" font-family="Ubuntu, sans-serif" font-weight="300" fill="{color}" fill-opacity="{opacity}" xml:space="preserve">{}</text>"#,
                pos.x,
                escape(line)
            );
        }
        return;
    }
    let _ = write!(
        svg,
        r#"<g opacity="{opacity}" fill="none" stroke="{color}" stroke-linecap="round" stroke-linejoin="round">"#
    );
    for line in item.outline(0.1) {
        let pts = &line.points;
        let Some(first) = pts.first() else { continue };
        if pts.iter().all(|p| p.1 == first.1) {
            let _ =
                write!(svg, r#"<path stroke-width="{}" d="M{} {}"#, first.1, first.0.x, first.0.y);
            for (p, _) in &pts[1..] {
                let _ = write!(svg, "L{} {}", p.x, p.y);
            }
            if pts.len() == 1 {
                let _ = write!(svg, "l0.001 0");
            }
            svg.push_str(if line.closed { r#"Z"/>"# } else { r#""/>"# });
        } else {
            for w in pts.windows(2) {
                let (a, b) = (w[0].0, w[1].0);
                let _ = write!(
                    svg,
                    r#"<path stroke-width="{}" d="M{} {}L{} {}"/>"#,
                    (w[0].1 + w[1].1) / 2.0,
                    a.x,
                    a.y,
                    b.x,
                    b.y
                );
            }
        }
    }
    svg.push_str("</g>");
}

fn escape(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).fold(
        String::with_capacity(text.len()),
        |mut out, c| {
            match c {
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                c => out.push(c),
            }
            out
        },
    )
}

fn parse(svg: &str, font: &[u8]) -> Result<usvg::Tree, ExportError> {
    let mut options = usvg::Options::default();
    let fonts = options.fontdb_mut();
    fonts.load_font_data(font.to_vec());
    let family = fonts.faces().next().map(|f| f.families[0].0.clone());
    if let Some(family) = family {
        fonts.set_sans_serif_family(family);
    }
    Ok(usvg::Tree::from_str(svg, &options)?)
}

pub fn to_png(svg: &str, scale: f32, font: &[u8]) -> Result<Vec<u8>, ExportError> {
    let tree = parse(svg, font)?;
    let size = tree.size();
    let scale = scale.min(MAX_PNG_SIDE / size.width().max(size.height()));
    let (w, h) = ((size.width() * scale).ceil() as u32, (size.height() * scale).ceil() as u32);
    let mut pixmap = tiny_skia::Pixmap::new(w, h).ok_or(ExportError::Size(w, h))?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    pixmap.encode_png().map_err(|e| ExportError::Png(e.to_string()))
}

pub fn to_pdf(svg: &str, font: &[u8]) -> Result<Vec<u8>, ExportError> {
    let tree = parse(svg, font)?;
    svg2pdf::to_pdf(&tree, svg2pdf::ConversionOptions::default(), svg2pdf::PageOptions::default())
        .map_err(|e| ExportError::Pdf(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Point, StrokePoint};

    fn drawing() -> Vec<Arc<Item>> {
        let p = |x, y, width| StrokePoint { pos: Point::new(x, y), width };
        let item = |kind, color| Arc::new(Item { kind, color, width: 10.0 });
        vec![
            item(Kind::Freehand(vec![p(10.0, 50.0, 1.0), p(90.0, 50.0, 1.0)]), [255, 0, 0, 255]),
            item(
                Kind::Freehand(vec![p(10.0, 80.0, 0.5), p(50.0, 80.0, 1.0), p(90.0, 80.0, 0.5)]),
                [0, 0, 255, 128],
            ),
            item(
                Kind::Text { pos: Point::new(5.0, 5.0), text: "a <b> & c".into(), size: 12.0 },
                [0, 0, 0, 255],
            ),
        ]
    }

    const VIEW: Bounds = Bounds { min: Point::new(0.0, 0.0), max: Point::new(100.0, 100.0) };

    #[test]
    fn png_has_ink_where_drawn_and_is_transparent_elsewhere() {
        let png = to_png(&to_svg(&drawing(), VIEW), 2.0, &[]).unwrap();
        let image = tiny_skia::Pixmap::decode_png(&png).unwrap();
        assert_eq!((image.width(), image.height()), (200, 200));
        let at = |x, y| image.pixel(x, y).unwrap().demultiply();
        assert_eq!((at(100, 100).red(), at(100, 100).alpha()), (255, 255));
        assert!(at(100, 160).alpha().abs_diff(128) <= 1);
        assert_eq!(at(199, 199).alpha(), 0);
    }

    #[test]
    fn huge_drawings_are_scaled_down() {
        let far = Bounds { min: Point::default(), max: Point::new(1e6, 10.0) };
        let png = to_png(&to_svg(&drawing(), far), 2.0, &[]).unwrap();
        assert!(tiny_skia::Pixmap::decode_png(&png).unwrap().width() <= 8193);
    }

    #[test]
    fn pdf_and_escaped_text_are_valid() {
        let svg = to_svg(&drawing(), VIEW);
        assert!(svg.contains("a &lt;b&gt; &amp; c"));
        assert!(to_pdf(&svg, &[]).unwrap().starts_with(b"%PDF"));
    }
}
