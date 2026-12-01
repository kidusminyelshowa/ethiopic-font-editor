//! A small picture of the font, saved in the .kid file as `thumbnail.png`
//! so Explorer and Finder can show a project without opening Hohe.

use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Transform};

use crate::geometry::{bounds_of, Contour, PointKind};
use crate::order::Order;
use crate::project::Project;

/// Width and height in pixels.
pub const SIZE: u32 = 256;

/// Up to four drawn glyphs: first-order fidel first, then symbols.
fn sample(project: &Project) -> Vec<(Vec<Contour>, f64)> {
    let mut fidel: Vec<_> = project
        .resolve_order(Order::Giiz)
        .into_iter()
        .filter_map(|f| {
            let ch = f.codepoint?;
            let contours: Vec<Contour> =
                f.contours.into_iter().map(|c| c.contour).filter(|c| !c.open).collect();
            (!contours.is_empty()).then_some((ch, contours, f.advance_width))
        })
        .collect();
    fidel.sort_by_key(|(ch, ..)| *ch);
    let mut out: Vec<(Vec<Contour>, f64)> = fidel.into_iter().map(|(_, c, a)| (c, a)).take(4).collect();
    for s in project.symbols.values() {
        if out.len() >= 4 {
            break;
        }
        let c: Vec<Contour> = project.symbol_outline(&s.id).into_iter().filter(|c| !c.open).collect();
        if !c.is_empty() {
            out.push((c, project.symbol_advance(&s.id)));
        }
    }
    out
}

fn path(contours: &[Contour], t: impl Fn(f64, f64) -> (f32, f32)) -> Option<tiny_skia::Path> {
    let mut pb = PathBuilder::new();
    for c in contours {
        let n = c.points.len();
        let Some(start) = c.points.iter().position(|p| p.is_on_curve()) else { continue };
        let at = |i: usize| {
            let p = c.points[(start + i) % n].pos;
            t(p.x, p.y)
        };
        let (x, y) = at(0);
        pb.move_to(x, y);
        let mut i = 1;
        while i <= n {
            let p = &c.points[(start + i) % n];
            if p.kind == PointKind::OffCurve && i + 2 <= n {
                let (a, b, e) = (at(i), at(i + 1), at(i + 2));
                pb.cubic_to(a.0, a.1, b.0, b.1, e.0, e.1);
                i += 3;
            } else {
                let (x, y) = at(i);
                pb.line_to(x, y);
                i += 1;
            }
        }
        pb.close();
    }
    pb.finish()
}

/// The thumbnail as PNG bytes, or nothing when no glyph is drawn yet.
pub fn thumbnail_png(project: &Project) -> Option<Vec<u8>> {
    let glyphs = sample(project);
    if glyphs.is_empty() {
        return None;
    }
    let mut pix = Pixmap::new(SIZE, SIZE)?;
    pix.fill(Color::WHITE);
    let mut ink = Paint::default();
    ink.set_color_rgba8(26, 26, 26, 255);
    ink.anti_alias = true;

    let cols = if glyphs.len() == 1 { 1 } else { 2 };
    let rows = glyphs.len().div_ceil(cols);
    let cell = f64::from(SIZE) / cols.max(rows) as f64;
    let pad = cell * 0.12;
    let y_off = (f64::from(SIZE) - cell * rows as f64) / 2.0;
    for (i, (contours, advance)) in glyphs.iter().enumerate() {
        let Some(r) = bounds_of(contours.iter()) else { continue };
        let (w, h) = ((r.max.x - r.min.x).max(advance * 0.2), (r.max.y - r.min.y).max(1.0));
        let scale = ((cell - 2.0 * pad) / w.max(h)).min((cell - 2.0 * pad) / h);
        let cx = (i % cols) as f64 * cell + cell / 2.0;
        let cy = y_off + (i / cols) as f64 * cell + cell / 2.0;
        let (mx, my) = ((r.min.x + r.max.x) / 2.0, (r.min.y + r.max.y) / 2.0);
        let t = |x: f64, y: f64| (((x - mx) * scale + cx) as f32, ((my - y) * scale + cy) as f32);
        if let Some(p) = path(contours, t) {
            pix.fill_path(&p, &ink, FillRule::Winding, Transform::identity(), None);
        }
    }
    pix.encode_png().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defaults::geez_project;
    use crate::geometry::Vec2;
    use crate::project::Metrics;

    #[test]
    fn a_drawn_project_gets_a_picture() {
        let mut p = geez_project(Metrics::default());
        assert_eq!(thumbnail_png(&p), None);
        p.bases.get_mut("ha").unwrap().contours =
            vec![Contour::rect(0, None, Vec2::new(60.0, 0.0), Vec2::new(140.0, 700.0))];
        p.after_edit();
        let png = thumbnail_png(&p).unwrap();
        assert_eq!(&png[1..4], b"PNG");
        let img = Pixmap::decode_png(&png).unwrap();
        assert_eq!((img.width(), img.height()), (SIZE, SIZE));
        let dark = img.pixels().iter().filter(|c| c.red() < 60).count();
        assert!(dark > 2000, "the stem is drawn: {dark} dark pixels");
        assert_eq!(thumbnail_png(&p), Some(png), "the same project gives the same bytes");
    }
}
