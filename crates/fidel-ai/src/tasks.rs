//! The two assists: a consistency review and spacing/kerning proposals.
//! Each sends pictures the editor renders plus the glyph table, and reads
//! back JSON in a fixed shape.

use fidel_core::Project;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::client::{AiError, Claude, Usage};
use crate::measure::{glyph_table, table_text};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewItem {
    /// The character the note is about.
    pub ch: String,
    /// weight, height, proportion, shape, spacing, order-marker
    pub category: String,
    /// error, warning or info
    pub severity: String,
    pub message: String,
    pub suggestion: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub summary: String,
    pub items: Vec<ReviewItem>,
    pub usage: Usage,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpacingProposal {
    pub ch: String,
    /// What the change applies to: `base:ha` or `symbol:uni1361`.
    #[serde(default)]
    pub target: String,
    pub lsb: i32,
    pub rsb: i32,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KernProposal {
    pub left: String,
    pub right: String,
    pub value: i32,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposals {
    pub summary: String,
    pub spacing: Vec<SpacingProposal>,
    pub kerning: Vec<KernProposal>,
    pub usage: Usage,
}

fn string() -> Value {
    json!({"type": "string"})
}

fn object(props: Value, required: &[&str]) -> Value {
    json!({"type": "object", "properties": props, "required": required, "additionalProperties": false})
}

pub fn review_schema() -> Value {
    let item = object(
        json!({
            "ch": string(),
            "category": {"type": "string", "enum": ["weight", "height", "proportion", "shape", "spacing", "order-marker"]},
            "severity": {"type": "string", "enum": ["error", "warning", "info"]},
            "message": string(),
            "suggestion": string(),
        }),
        &["ch", "category", "severity", "message", "suggestion"],
    );
    object(json!({"summary": string(), "items": {"type": "array", "items": item}}), &["summary", "items"])
}

pub fn proposals_schema() -> Value {
    let int = json!({"type": "integer"});
    let spacing = object(
        json!({"ch": string(), "lsb": int, "rsb": int, "reason": string()}),
        &["ch", "lsb", "rsb", "reason"],
    );
    let kern = object(
        json!({"left": string(), "right": string(), "value": int, "reason": string()}),
        &["left", "right", "value", "reason"],
    );
    object(
        json!({
            "summary": string(),
            "spacing": {"type": "array", "items": spacing},
            "kerning": {"type": "array", "items": kern},
        }),
        &["summary", "spacing", "kerning"],
    )
}

const REVIEW_SYSTEM: &str = "You review an Ethiopic (Ge'ez script) typeface in progress for a type designer. \
The first image is a sheet of the drawn glyphs, each labelled with its character. \
A table gives each glyph's advance, sidebearings and ink extent in font units. \
Ethiopic letters are built from a base (the 1st order) plus order markers: the 2nd order's foot stroke, the 3rd's foot, \
the 4th's shortened leg, the 5th's ring, the 6th's bend and the 7th's loop or bar. \
Look for inconsistencies a designer would fix: stroke weight that differs between glyphs, tops or bottoms off the shared \
Pa-height, proportions out of family, order markers drawn differently from family to family, and spacing that looks uneven. \
Only report problems you can tie to a specific character, most important first, at most 30. Say what to change in a few words. \
Write in plain English for a designer.";

const SPACING_SYSTEM: &str = "You space and kern an Ethiopic (Ge'ez script) typeface for a type designer. \
The image shows text set in the font as it is now. A table gives each glyph's advance, left and right sidebearings and ink \
extent in font units. Propose new left and right sidebearings only for glyphs whose spacing looks uneven against the rest, \
keeping the overall texture even (aim for similar white space between letters, as the eye sees it). Then propose kerning \
only for pairs that still collide or gape after that spacing, using characters from the table. Values are font units; \
negative kerning tightens. Keep changes few and give a short reason for each. At most 40 spacing changes and 40 pairs.";

/// Sheet of glyphs in, notes per character out.
pub fn review(claude: &Claude, project: &Project, sheet_png: &str) -> Result<Review, AiError> {
    let rows = glyph_table(project);
    if rows.is_empty() {
        return Err(AiError::BadAnswer("Nothing is drawn yet.".into()));
    }
    let text = format!(
        "Units per em {}, Pa-top {}, Pa-bottom {}.\n\n{}",
        project.metrics.units_per_em,
        project.metrics.pa_top,
        project.metrics.pa_bottom,
        table_text(&rows)
    );
    let (v, usage) = claude.ask(REVIEW_SYSTEM, &text, &[sheet_png.to_string()], &review_schema())?;
    read_review(&v, usage)
}

pub fn read_review(v: &Value, usage: Usage) -> Result<Review, AiError> {
    let summary = v["summary"].as_str().unwrap_or_default().to_string();
    let items: Vec<ReviewItem> =
        serde_json::from_value(v["items"].clone()).map_err(|e| AiError::BadAnswer(e.to_string()))?;
    Ok(Review { summary, items, usage })
}

/// Text set in the font in, spacing and kerning proposals out. Proposals
/// for characters the project does not have are dropped.
pub fn propose_spacing(
    claude: &Claude,
    project: &Project,
    proof_png: &str,
    sample: &str,
) -> Result<Proposals, AiError> {
    let rows = glyph_table(project);
    if rows.is_empty() {
        return Err(AiError::BadAnswer("Nothing is drawn yet.".into()));
    }
    let text = format!(
        "Units per em {}. The image shows: {sample}\n\n{}",
        project.metrics.units_per_em,
        table_text(&rows)
    );
    let (v, usage) = claude.ask(SPACING_SYSTEM, &text, &[proof_png.to_string()], &proposals_schema())?;
    read_proposals(project, &v, usage)
}

pub fn read_proposals(project: &Project, v: &Value, usage: Usage) -> Result<Proposals, AiError> {
    let rows = glyph_table(project);
    let target_of = |ch: &str| rows.iter().find(|r| r.ch.to_string() == ch).map(|r| r.target.clone());
    let mut spacing: Vec<SpacingProposal> =
        serde_json::from_value(v["spacing"].clone()).map_err(|e| AiError::BadAnswer(e.to_string()))?;
    spacing.retain_mut(|s| match target_of(&s.ch) {
        Some(t) => {
            s.target = t;
            true
        }
        None => false,
    });
    let mut kerning: Vec<KernProposal> =
        serde_json::from_value(v["kerning"].clone()).map_err(|e| AiError::BadAnswer(e.to_string()))?;
    let one_char = |s: &str| s.chars().count() == 1;
    kerning.retain(|k| one_char(&k.left) && one_char(&k.right) && k.value != 0);
    Ok(Proposals { summary: v["summary"].as_str().unwrap_or_default().to_string(), spacing, kerning, usage })
}
