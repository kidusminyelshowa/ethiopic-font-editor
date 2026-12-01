//! SVG path data in and out, in font units with y pointing down (the way
//! models are used to drawing): y_svg = flip - y.

use fidel_core::geometry::{Contour, Point, PointKind, Vec2};

/// Contours as SVG path data with y pointing down.
pub fn to_svg_down(contours: &[Contour], flip: f64) -> String {
    let flipped: Vec<Contour> = contours
        .iter()
        .filter(|c| !c.open)
        .map(|c| {
            let mut c = c.clone();
            c.points.iter_mut().for_each(|p| {
                p.pos.x = p.pos.x.round();
                p.pos.y = (flip - p.pos.y).round();
            });
            c
        })
        .collect();
    fidel_core::geometry::svg_path(&flipped)
}

fn numbers(s: &str) -> Vec<f64> {
    // Split on anything that cannot be part of a number, and before a
    // sign that starts a new one ("10-5" is two numbers).
    let mut out = Vec::new();
    let mut cur = String::new();
    let flush = |cur: &mut String, out: &mut Vec<f64>| {
        if let Ok(v) = cur.parse() {
            out.push(v);
        }
        cur.clear();
    };
    for ch in s.chars() {
        match ch {
            '0'..='9' | '.' => {
                if ch == '.' && cur.contains('.') {
                    flush(&mut cur, &mut out);
                }
                cur.push(ch);
            }
            '-' | '+' => {
                if !cur.is_empty() && !cur.ends_with('e') {
                    flush(&mut cur, &mut out);
                }
                cur.push(ch);
            }
            'e' | 'E' if !cur.is_empty() => cur.push('e'),
            _ => flush(&mut cur, &mut out),
        }
    }
    flush(&mut cur, &mut out);
    out
}

/// Parse SVG path data (M L H V C S Q T Z, absolute or relative) with y
/// pointing down into closed contours with y up. Quadratic segments become
/// cubics; arcs are not supported and end the path.
pub fn parse_svg_down(d: &str, flip: f64, first_id: u32) -> Result<Vec<Contour>, String> {
    // Tokenize into (command, numbers).
    let mut cmds: Vec<(char, Vec<f64>)> = Vec::new();
    let mut start = None;
    let chars: Vec<(usize, char)> = d.char_indices().collect();
    for &(i, ch) in &chars {
        if ch.is_ascii_alphabetic() && ch != 'e' && ch != 'E' {
            if let Some((c, s)) = start {
                cmds.push((c, numbers(&d[s..i])));
            }
            start = Some((ch, i + ch.len_utf8()));
        }
    }
    if let Some((c, s)) = start {
        cmds.push((c, numbers(&d[s..])));
    }

    let up = |p: Vec2| Vec2::new(p.x, flip - p.y);
    let mut contours: Vec<Contour> = Vec::new();
    let mut pts: Vec<Point> = Vec::new();
    let (mut cur, mut sub_start) = (Vec2::new(0.0, 0.0), Vec2::new(0.0, 0.0));
    let mut last_c2: Option<Vec2> = None; // for S
    let mut last_q: Option<Vec2> = None; // for T
    let mut id = 0u32;
    let mut next_id = || {
        id += 1;
        id - 1
    };
    let finish = |pts: &mut Vec<Point>, contours: &mut Vec<Contour>| {
        if pts.len() < 2 {
            pts.clear();
            return;
        }
        // A last on-curve point on top of the first closes the contour: the
        // first point takes its kind and the duplicate goes.
        let first = pts[0].pos;
        let last = pts.last().expect("len >= 2");
        if last.is_on_curve() && {
            let d = last.pos - first;
            d.x.hypot(d.y) < 0.5
        } {
            let kind = last.kind;
            pts.pop();
            pts[0].kind = kind;
        }
        let points = std::mem::take(pts);
        let cid = first_id + contours.len() as u32;
        let mut points = points;
        for (i, p) in points.iter_mut().enumerate() {
            p.id = i as u32;
        }
        contours.push(Contour::new(cid, None, points));
    };
    for (c, args) in cmds {
        let rel = c.is_ascii_lowercase();
        let at =
            |x: f64, y: f64, cur: Vec2| if rel { Vec2::new(cur.x + x, cur.y + y) } else { Vec2::new(x, y) };
        match c.to_ascii_uppercase() {
            'M' => {
                finish(&mut pts, &mut contours);
                for (k, xy) in args.as_chunks::<2>().0.iter().enumerate() {
                    cur = at(xy[0], xy[1], cur);
                    if k == 0 {
                        sub_start = cur;
                    }
                    let p = up(cur);
                    pts.push(Point::line(next_id(), p.x, p.y));
                }
                last_c2 = None;
                last_q = None;
            }
            'L' => {
                for xy in args.as_chunks::<2>().0 {
                    cur = at(xy[0], xy[1], cur);
                    let p = up(cur);
                    pts.push(Point::line(next_id(), p.x, p.y));
                }
                last_c2 = None;
                last_q = None;
            }
            'H' | 'V' => {
                for &v in &args {
                    cur = match (c.to_ascii_uppercase(), rel) {
                        ('H', true) => Vec2::new(cur.x + v, cur.y),
                        ('H', false) => Vec2::new(v, cur.y),
                        (_, true) => Vec2::new(cur.x, cur.y + v),
                        _ => Vec2::new(cur.x, v),
                    };
                    let p = up(cur);
                    pts.push(Point::line(next_id(), p.x, p.y));
                }
                last_c2 = None;
                last_q = None;
            }
            'C' | 'S' => {
                let n = if c.eq_ignore_ascii_case(&'C') { 6 } else { 4 };
                for a in args.chunks_exact(n) {
                    let (c1, c2, end) = if n == 6 {
                        (at(a[0], a[1], cur), at(a[2], a[3], cur), at(a[4], a[5], cur))
                    } else {
                        let c1 = last_c2.map_or(cur, |h| Vec2::new(2.0 * cur.x - h.x, 2.0 * cur.y - h.y));
                        (c1, at(a[0], a[1], cur), at(a[2], a[3], cur))
                    };
                    for (q, kind) in
                        [(c1, PointKind::OffCurve), (c2, PointKind::OffCurve), (end, PointKind::Curve)]
                    {
                        let p = up(q);
                        let mut pt = Point::off(next_id(), p.x, p.y);
                        pt.kind = kind;
                        pts.push(pt);
                    }
                    last_c2 = Some(c2);
                    cur = end;
                }
                last_q = None;
            }
            'Q' | 'T' => {
                let n = if c.eq_ignore_ascii_case(&'Q') { 4 } else { 2 };
                for a in args.chunks_exact(n) {
                    let (q, end) = if n == 4 {
                        (at(a[0], a[1], cur), at(a[2], a[3], cur))
                    } else {
                        (
                            last_q.map_or(cur, |h| Vec2::new(2.0 * cur.x - h.x, 2.0 * cur.y - h.y)),
                            at(a[0], a[1], cur),
                        )
                    };
                    let c1 = Vec2::new(cur.x + 2.0 / 3.0 * (q.x - cur.x), cur.y + 2.0 / 3.0 * (q.y - cur.y));
                    let c2 = Vec2::new(end.x + 2.0 / 3.0 * (q.x - end.x), end.y + 2.0 / 3.0 * (q.y - end.y));
                    for (v, kind) in
                        [(c1, PointKind::OffCurve), (c2, PointKind::OffCurve), (end, PointKind::Curve)]
                    {
                        let p = up(v);
                        let mut pt = Point::off(next_id(), p.x, p.y);
                        pt.kind = kind;
                        pts.push(pt);
                    }
                    last_q = Some(q);
                    cur = end;
                }
                last_c2 = None;
            }
            'Z' => {
                finish(&mut pts, &mut contours);
                cur = sub_start;
                last_c2 = None;
                last_q = None;
            }
            'A' => return Err("arcs are not supported".into()),
            other => return Err(format!("unknown path command {other}")),
        }
    }
    finish(&mut pts, &mut contours);
    contours.retain(|c| c.validate().is_ok());
    if contours.is_empty() {
        return Err("no closed shapes in the drawing".into());
    }
    Ok(contours)
}
