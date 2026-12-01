//! Drafting an outline for an empty base or symbol in the style of the
//! drawn ones. The answer is a proposal: the editor shows it and the
//! designer uses it as the drawing, as a background, or not at all.

use fidel_core::component::reverse;
use fidel_core::geometry::{bounds_of, svg_path, Contour};
use fidel_core::Project;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::client::{AiError, Ask, Usage};
use crate::measure::glyph_table;
use crate::svgpath::{parse_svg_down, to_svg_down};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    pub target: String,
    pub contours: Vec<Contour>,
    /// The outline as y-up path data, for a preview.
    pub preview: String,
    pub advance: i32,
    pub upm: u16,
    pub notes: String,
    pub usage: Usage,
}

pub fn draft_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "svg_path": {"type": "string"},
            "advance": {"type": "integer"},
            "notes": {"type": "string"}
        },
        "required": ["svg_path", "advance", "notes"],
        "additionalProperties": false
    })
}

const DRAFT_SYSTEM: &str = "You draft one glyph of an Ethiopic (Ge'ez script) typeface for a type designer, \
matching the style of the glyphs already drawn: stroke weight, contrast, terminals, curve shapes, \
proportions and sidebearings. Coordinates are font units with y pointing down: y = 0 is the top of the em \
and the baseline is at y = em height minus descender, as stated. The image shows the character to draw in \
a reference font; follow its structure, not its style. Answer with one SVG path of closed shapes using only \
M, L, C, Q and Z commands with absolute coordinates, counters as separate closed shapes, plus the advance \
width and one or two sentences of notes on what to check.";

/// The y-up height that becomes y = 0 in the drawing the model sees.
fn top_line(project: &Project) -> f64 {
    (f64::from(project.metrics.units_per_em) * 0.8).round()
}

/// Up to four drawn glyphs as style examples, with their characters.
fn examples(project: &Project, flip: f64) -> String {
    let rows = glyph_table(project);
    let mut out = String::new();
    for r in rows.iter().take(4) {
        let contours: Vec<Contour> = if let Some(id) = r.target.strip_prefix("base:") {
            project.bases.get(id).map(|b| b.contours.clone()).unwrap_or_default()
        } else if let Some(id) = r.target.strip_prefix("symbol:") {
            project.symbol_outline(id)
        } else {
            Vec::new()
        };
        if contours.is_empty() {
            continue;
        }
        out.push_str(&format!("{} advance {}: {}\n", r.ch, r.advance, to_svg_down(&contours, flip)));
    }
    out
}

/// Outer contours clockwise, counters counter-clockwise (TrueType order),
/// judged by how many other contours' bounds hold each one.
pub fn fix_directions(contours: &mut [Contour]) {
    let boxes: Vec<_> = contours.iter().map(|c| bounds_of([c])).collect();
    for i in 0..contours.len() {
        let Some(b) = boxes[i] else { continue };
        let depth = boxes
            .iter()
            .enumerate()
            .filter(|(j, o)| {
                *j != i
                    && o.is_some_and(|o| {
                        o.min.x <= b.min.x && o.min.y <= b.min.y && o.max.x >= b.max.x && o.max.y >= b.max.y
                    })
            })
            .count();
        let c = &mut contours[i];
        let n = c.points.len();
        let area: f64 = (0..n)
            .map(|k| {
                let (a, b) = (c.points[k].pos, c.points[(k + 1) % n].pos);
                a.x * b.y - b.x * a.y
            })
            .sum();
        let want_clockwise = depth % 2 == 0;
        if (area < 0.0) != want_clockwise {
            reverse(c);
        }
    }
}

/// Draft `ch` for `target` (`base:ha`, `symbol:uni1361`) from a picture of
/// the character in a reference font.
pub fn draft_glyph(
    ai: &dyn Ask,
    project: &Project,
    target: &str,
    ch: char,
    reference_png: &str,
) -> Result<Draft, AiError> {
    let m = &project.metrics;
    let flip = top_line(project);
    let ex = examples(project, flip);
    if ex.is_empty() {
        return Err(AiError::BadAnswer("Draw a few glyphs first, so there is a style to follow.".into()));
    }
    let text = format!(
        "Draw {ch} (U+{:04X}).\nUnits per em {}. With y down: the baseline is at y = {}, Pa-top at y = {}, \
         Pa-bottom at y = {}.\n\nDrawn glyphs in this typeface, as SVG paths:\n{ex}",
        ch as u32,
        m.units_per_em,
        flip,
        flip - m.pa_top,
        flip - m.pa_bottom,
    );
    let (v, usage) = ai.ask(DRAFT_SYSTEM, &text, &[reference_png.to_string()], &draft_schema())?;
    read_draft(project, target, &v, usage)
}

pub fn read_draft(project: &Project, target: &str, v: &Value, usage: Usage) -> Result<Draft, AiError> {
    let d = v["svg_path"].as_str().unwrap_or_default();
    let mut contours = parse_svg_down(d, top_line(project), 0).map_err(AiError::BadAnswer)?;
    fix_directions(&mut contours);
    let advance = v["advance"].as_i64().unwrap_or(0) as i32;
    let advance = if advance > 0 {
        advance
    } else {
        let half = i32::from(project.metrics.units_per_em) / 2;
        bounds_of(&contours).map_or(half, |r| (r.max.x + r.min.x.max(0.0)) as i32)
    };
    Ok(Draft {
        target: target.to_string(),
        preview: svg_path(&contours),
        contours,
        advance,
        upm: project.metrics.units_per_em,
        notes: v["notes"].as_str().unwrap_or_default().to_string(),
        usage,
    })
}
