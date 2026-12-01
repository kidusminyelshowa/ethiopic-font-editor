//! The numbers Claude reads alongside the pictures: each base and symbol
//! with its width, sidebearings and ink height.

use fidel_core::geometry::bounds_of;
use fidel_core::order::Order;
use fidel_core::Project;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlyphRow {
    /// `base:ha` or `symbol:uni1361`: what a spacing change applies to.
    pub target: String,
    pub ch: char,
    pub advance: i32,
    pub lsb: i32,
    pub rsb: i32,
    pub bottom: i32,
    pub top: i32,
}

/// Every drawn base (as its 1st-order fidel) and symbol.
pub fn glyph_table(project: &Project) -> Vec<GlyphRow> {
    let mut rows = Vec::new();
    let first = project.resolve_order(Order::Giiz);
    for id in project.bases.keys() {
        let Some(f) = first
            .iter()
            .filter(|f| project.families.get(&f.family).is_some_and(|fam| &fam.base == id))
            .min_by_key(|f| f.codepoint)
        else {
            continue;
        };
        let Some(ch) = f.codepoint else { continue };
        let contours: Vec<_> = f.contours.iter().map(|c| &c.contour).filter(|c| !c.open).collect();
        if let Some(r) = bounds_of(contours) {
            rows.push(row(format!("base:{id}"), ch, f.advance_width, r));
        }
    }
    for s in project.symbols.values() {
        let outline = project.symbol_outline(&s.id);
        if let Some(r) = bounds_of(outline.iter().filter(|c| !c.open)) {
            rows.push(row(format!("symbol:{}", s.id), s.codepoint, project.symbol_advance(&s.id), r));
        }
    }
    rows.sort_by_key(|r| r.ch);
    rows
}

fn row(target: String, ch: char, advance: f64, r: fidel_core::Rect) -> GlyphRow {
    GlyphRow {
        target,
        ch,
        advance: advance.round() as i32,
        lsb: r.min.x.round() as i32,
        rsb: (advance - r.max.x).round() as i32,
        bottom: r.min.y.round() as i32,
        top: r.max.y.round() as i32,
    }
}

/// The table as tab-separated text, the compact form Claude reads.
pub fn table_text(rows: &[GlyphRow]) -> String {
    let mut s = String::from("char\tadvance\tlsb\trsb\tbottom\ttop\n");
    for r in rows {
        s.push_str(&format!("{}\t{}\t{}\t{}\t{}\t{}\n", r.ch, r.advance, r.lsb, r.rsb, r.bottom, r.top));
    }
    s
}
