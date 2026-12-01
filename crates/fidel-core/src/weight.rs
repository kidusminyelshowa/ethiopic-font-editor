//! A bolder or lighter master drafted from the drawn one: every outline
//! grows (or shrinks) along its normals, keeping its points, so the new
//! master stays compatible for interpolation.

use crate::fidel::FidelState;
use crate::geometry::{bounds_of, Contour, Vec2};
use crate::project::Project;

/// How much of the change goes to horizontal strokes. Type designers
/// thicken stems more than bars.
pub const VERTICAL_SHARE: f64 = 0.6;

fn unit(v: Vec2) -> Option<Vec2> {
    let l = v.x.hypot(v.y);
    (l > 1e-9).then(|| Vec2::new(v.x / l, v.y / l))
}

/// Twice the signed area: negative for clockwise in y-up.
fn area(c: &Contour) -> f64 {
    let n = c.points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (c.points[i].pos, c.points[(i + 1) % n].pos);
            a.x * b.y - b.x * a.y
        })
        .sum()
}

/// Grow each closed contour's ink by `delta` in total stroke width (half on
/// each side), with horizontal strokes getting `VERTICAL_SHARE` of it, then
/// bring the drawing back to its original height so baselines and tops stay
/// on their lines. Negative `delta` thins. Point count and order are kept.
pub fn embolden(cs: &mut [Contour], delta: f64) {
    if cs.is_empty() || delta == 0.0 {
        return;
    }
    let before = bounds_of(cs.iter().filter(|c| !c.open));
    let boxes: Vec<_> = cs.iter().map(|c| c.bounds()).collect();
    for i in 0..cs.len() {
        if cs[i].open || cs[i].points.len() < 3 {
            continue;
        }
        // Outer shapes run clockwise and counters the other way; when a
        // contour runs against that, its ink is on the other side.
        let depth = boxes
            .iter()
            .enumerate()
            .filter(|(j, o)| {
                *j != i
                    && matches!((o, boxes[i]), (Some(o), Some(b))
                        if o.min.x <= b.min.x && o.min.y <= b.min.y && o.max.x >= b.max.x && o.max.y >= b.max.y)
            })
            .count();
        let c = &cs[i];
        let clockwise = area(c) < 0.0;
        let side = if clockwise == (depth % 2 == 0) { 1.0 } else { -1.0 };
        let n = c.points.len();
        let pos: Vec<Vec2> = c.points.iter().map(|p| p.pos).collect();
        // Away from the ink at each on-curve point, from the directions to
        // its neighbours (handles included), with a miter limit.
        let mut shift = vec![Vec2::default(); n];
        for k in 0..n {
            if !c.points[k].is_on_curve() {
                continue;
            }
            let prev =
                (1..n).map(|s| pos[(k + n - s) % n]).find(|p| (*p - pos[k]).x.hypot((*p - pos[k]).y) > 1e-6);
            let next =
                (1..n).map(|s| pos[(k + s) % n]).find(|p| (*p - pos[k]).x.hypot((*p - pos[k]).y) > 1e-6);
            let (Some(prev), Some(next)) = (prev, next) else { continue };
            let (Some(t_in), Some(t_out)) = (unit(pos[k] - prev), unit(next - pos[k])) else { continue };
            let left = |t: Vec2| Vec2::new(-t.y * side, t.x * side);
            let (n_in, n_out) = (left(t_in), left(t_out));
            let Some(m) = unit(n_in + n_out) else { continue };
            let cos = (m.x * n_in.x + m.y * n_in.y).max(0.5);
            let s = delta / 2.0 / cos;
            shift[k] = Vec2::new(m.x * s, m.y * s * VERTICAL_SHARE);
        }
        // Handles go with their on-curve point: the first after a point
        // belongs to it, the second to the point that follows.
        for k in 0..n {
            if c.points[k].is_on_curve() {
                continue;
            }
            let owner =
                if cs[i].points[(k + n - 1) % n].is_on_curve() { (k + n - 1) % n } else { (k + 1) % n };
            shift[k] = shift[owner];
        }
        for (p, d) in cs[i].points.iter_mut().zip(shift) {
            p.pos += d;
        }
    }
    // Back to the original height.
    if let (Some(b), Some(a)) = (before, bounds_of(cs.iter().filter(|c| !c.open))) {
        let h = a.max.y - a.min.y;
        if h > 1e-6 {
            let k = (b.max.y - b.min.y) / h;
            for c in cs.iter_mut() {
                for p in &mut c.points {
                    p.pos.y = b.min.y + (p.pos.y - a.min.y) * k;
                }
            }
        }
    }
}

impl Project {
    /// Make the drawings of the master being edited bolder by `delta` units
    /// of stem width (negative for lighter): outlines grow along their
    /// normals, glyphs widen by `delta` so sidebearings hold, and anchors
    /// and placed components move with them. A starting point for a bold or
    /// light master, to refine by hand.
    pub fn embolden_master(&mut self, delta: f64) {
        let half = Vec2::new(delta / 2.0, 0.0);
        let shift = |cs: &mut Vec<Contour>| cs.iter_mut().for_each(|c| c.translate(half));
        for b in self.bases.values_mut() {
            embolden(&mut b.contours, delta);
            shift(&mut b.contours);
            b.anchors.values_mut().for_each(|a| *a += half);
            b.components.iter_mut().for_each(|r| r.at += half);
            b.advance_width = (b.advance_width + delta).max(0.0);
        }
        for a in self.alterations.values_mut() {
            embolden(&mut a.contours, delta);
            shift(&mut a.contours);
        }
        for s in self.symbols.values_mut() {
            embolden(&mut s.contours, delta);
            shift(&mut s.contours);
            s.anchors.values_mut().for_each(|a| *a += half);
            s.components.iter_mut().for_each(|r| r.at += half);
            s.advance_width = (s.advance_width + delta).max(0.0);
        }
        for c in self.components.values_mut() {
            embolden(&mut c.contours, delta);
            c.states.iter_mut().for_each(|s| embolden(&mut s.contours, delta));
        }
        for f in self.families.values_mut() {
            for fi in f.fidels.values_mut() {
                if let FidelState::Detached { contours } = &mut fi.state {
                    embolden(contours, delta);
                    shift(contours);
                }
            }
        }
        self.after_edit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stem() -> Contour {
        // Clockwise in y-up: up the left side, across, down the right.
        let mut c = Contour::rect(0, None, Vec2::new(100.0, 0.0), Vec2::new(180.0, 700.0));
        if area(&c) > 0.0 {
            crate::component::reverse(&mut c);
        }
        c
    }

    #[test]
    fn a_stem_gets_wider_and_keeps_its_height() {
        let mut cs = vec![stem()];
        embolden(&mut cs, 40.0);
        let r = cs[0].bounds().unwrap();
        assert!((r.min.x - 80.0).abs() < 1e-6 && (r.max.x - 200.0).abs() < 1e-6, "{r:?}");
        assert!((r.min.y - 0.0).abs() < 1e-6 && (r.max.y - 700.0).abs() < 1e-6, "{r:?}");
        assert_eq!(cs[0].points.len(), 4);
    }

    #[test]
    fn a_counter_gets_smaller_even_when_drawn_the_wrong_way() {
        let outer = Contour::rect(0, None, Vec2::new(0.0, 0.0), Vec2::new(500.0, 500.0));
        let inner = Contour::rect(1, None, Vec2::new(100.0, 100.0), Vec2::new(400.0, 400.0));
        let mut cs = vec![outer, inner];
        embolden(&mut cs, 40.0);
        let o = cs[0].bounds().unwrap();
        let i = cs[1].bounds().unwrap();
        assert!(o.max.x > 500.0 && i.min.x > 100.0 && i.max.x < 400.0, "{o:?} {i:?}");
        assert!(i.min.y > 100.0 && i.max.y < 400.0, "{i:?}");
    }

    #[test]
    fn lighter_is_the_other_way() {
        let mut cs = vec![stem()];
        embolden(&mut cs, -20.0);
        let r = cs[0].bounds().unwrap();
        assert!((r.max.x - r.min.x - 60.0).abs() < 1e-6, "{r:?}");
    }
}
