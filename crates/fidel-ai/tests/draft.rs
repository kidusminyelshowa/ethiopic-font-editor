//! Outlines to and from the SVG the model reads and writes, and a draft
//! read back from a canned answer.

use std::sync::Mutex;

use fidel_ai::draft::{draft_glyph, fix_directions};
use fidel_ai::svgpath::{parse_svg_down, to_svg_down};
use fidel_ai::{AiError, Ask, Usage};
use fidel_core::defaults::geez_project;
use fidel_core::geometry::bounds_of;
use fidel_core::*;
use serde_json::{json, Value};

fn area(c: &Contour) -> f64 {
    let n = c.points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (c.points[i].pos, c.points[(i + 1) % n].pos);
            a.x * b.y - b.x * a.y
        })
        .sum()
}

#[test]
fn rectangles_survive_the_round_trip() {
    let c = Contour::rect(0, None, Vec2::new(60.0, 0.0), Vec2::new(140.0, 700.0));
    let d = to_svg_down(std::slice::from_ref(&c), 800.0);
    assert!(d.contains("800"), "y flips: the baseline sits at 800 in {d}");
    let back = parse_svg_down(&d, 800.0, 0).unwrap();
    assert_eq!(back.len(), 1);
    let mut a: Vec<_> = c.points.iter().map(|p| (p.pos.x, p.pos.y)).collect();
    let mut b: Vec<_> = back[0].points.iter().map(|p| (p.pos.x, p.pos.y)).collect();
    a.sort_by(|x, y| x.partial_cmp(y).unwrap());
    b.sort_by(|x, y| x.partial_cmp(y).unwrap());
    assert_eq!(a, b);
}

#[test]
fn curves_relative_moves_and_quadratics_parse() {
    // A closed curve back onto the start: the duplicate point goes and the
    // first point takes the curve's kind.
    let cs = parse_svg_down("M100 100 C150 50 250 50 300 100 L300 300 Q200 400 100 300 C 80 250 80 150 100 100Z m10,10 h20v20h-20z", 800.0, 5).unwrap();
    assert_eq!(cs.len(), 2);
    assert_eq!(cs[0].id, 5);
    assert_eq!(cs[0].points[0].kind, PointKind::Curve);
    assert_eq!(cs[0].points[0].pos, Vec2::new(100.0, 700.0));
    assert_eq!(cs[0].points.iter().filter(|p| p.is_on_curve()).count(), 4);
    assert_eq!(cs[1].points[1].pos, Vec2::new(130.0, 690.0));
    assert!(parse_svg_down("M0 0 A 5 5 0 0 1 10 10", 800.0, 0).is_err());
    assert!(parse_svg_down("", 800.0, 0).is_err());
    assert_eq!(
        parse_svg_down("M1e2-5L200-5 200,100Z", 0.0, 0).unwrap()[0].points[0].pos,
        Vec2::new(100.0, 5.0)
    );
}

#[test]
fn outer_contours_turn_clockwise_and_counters_the_other_way() {
    let mut cs = parse_svg_down("M0 0 H500 V500 H0 Z M100 100 H400 V400 H100 Z", 800.0, 0).unwrap();
    // Reverse the outer one so both turn the same way first.
    if area(&cs[0]) * area(&cs[1]) < 0.0 {
        fidel_core::component::reverse(&mut cs[1]);
    }
    fix_directions(&mut cs);
    assert!(area(&cs[0]) < 0.0, "outer clockwise");
    assert!(area(&cs[1]) > 0.0, "counter counter-clockwise");
}

struct Canned(Mutex<Option<String>>, Value);

impl Ask for Canned {
    fn ask(
        &self,
        _system: &str,
        text: &str,
        images: &[String],
        _schema: &Value,
    ) -> Result<(Value, Usage), AiError> {
        assert_eq!(images.len(), 1);
        *self.0.lock().unwrap() = Some(text.to_string());
        Ok((self.1.clone(), Usage { input_tokens: 10, output_tokens: 5, cost_usd: 0.0 }))
    }
}

#[test]
fn a_draft_follows_the_drawn_glyphs() {
    let mut p = geez_project(Metrics::default());
    let empty = Canned(Mutex::new(None), json!({}));
    assert!(draft_glyph(&empty, &p, "base:la", 'ለ', "AAAA").is_err(), "nothing to follow yet");
    let ha = p.bases.get_mut("ha").unwrap();
    ha.advance_width = 600.0;
    ha.contours = vec![Contour::rect(0, None, Vec2::new(60.0, 0.0), Vec2::new(140.0, 700.0))];
    let ai = Canned(
        Mutex::new(None),
        json!({"svg_path": "M60 800 L60 100 L140 100 L140 800 Z", "advance": 580, "notes": "Check the foot."}),
    );
    let d = draft_glyph(&ai, &p, "base:la", 'ለ', "AAAA").unwrap();
    let sent = ai.0.lock().unwrap().clone().unwrap();
    assert!(sent.contains("ሀ advance 600"), "examples go along: {sent}");
    assert!(sent.contains("U+1208"));
    assert_eq!((d.target.as_str(), d.advance, d.notes.as_str()), ("base:la", 580, "Check the foot."));
    let r = bounds_of(&d.contours).unwrap();
    assert_eq!((r.min.y, r.max.y), (0.0, 700.0));
    assert!(area(&d.contours[0]) < 0.0);
    assert!(!d.preview.is_empty());
}
