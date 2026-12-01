//! Font info that goes into OS/2 and name: Unicode ranges, weight and
//! width classes, localized names and vertical metrics.

use std::collections::BTreeMap;

use fidel_core::geometry::bounds_of;
use fidel_core::{Contour, Project};

/// Line spacing written to hhea and OS/2, in font units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VerticalMetrics {
    pub ascender: i16,
    pub descender: i16,
    pub line_gap: i16,
    pub win_ascent: u16,
    pub win_descent: u16,
    /// Highest and lowest ink of any glyph in any master.
    pub y_max: i16,
    pub y_min: i16,
}

/// A glyph whose ink reaches past the Windows ascent or descent, where
/// Windows cuts it off.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Clipped {
    pub ch: char,
    pub master: String,
    pub y_max: i16,
    pub y_min: i16,
}

fn round16(v: f64) -> i16 {
    v.round().clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16
}

/// Ink extents of every exported glyph in every master, by character.
fn extents(project: &Project) -> Vec<(String, char, f64, f64)> {
    let mut out = Vec::new();
    for i in 0..project.master_count() {
        let p = project.master_project(i);
        let master = p.design.masters.get(i).map_or_else(|| "Default".to_string(), |m| m.name.clone());
        for (ch, outline, _) in crate::collect_items(&p) {
            let closed: Vec<&Contour> = outline.iter().filter(|c| !c.open && c.points.len() >= 2).collect();
            if let Some(r) = bounds_of(closed) {
                out.push((master.clone(), ch, r.max.y, r.min.y));
            }
        }
    }
    out
}

/// Vertical metrics shared by every master and instance: room for the
/// tallest and deepest ink of all masters, at least an 80/20 split of the
/// em, and whatever the designer set by hand.
pub fn vertical_metrics(project: &Project) -> VerticalMetrics {
    let upm = f64::from(project.metrics.units_per_em);
    let ext = extents(project);
    let y_max = ext.iter().map(|e| e.2).fold(project.metrics.pa_top, f64::max);
    let y_min = ext.iter().map(|e| e.3).fold(0.0, f64::min);
    let o = project.info.vertical;
    let ascender = round16(o.ascender.unwrap_or((upm * 0.8).max(y_max)));
    let descender = round16(o.descender.map(|d| -d.abs()).unwrap_or((-upm * 0.2).min(y_min)));
    let line_gap = round16(o.line_gap.unwrap_or(upm * 0.2).max(0.0));
    let win_ascent =
        o.win_ascent.unwrap_or(f64::from(ascender).max(y_max)).round().clamp(0.0, 65535.0) as u16;
    let win_descent = o
        .win_descent
        .map(f64::abs)
        .unwrap_or((-f64::from(descender)).max(-y_min))
        .round()
        .clamp(0.0, 65535.0) as u16;
    VerticalMetrics {
        ascender,
        descender,
        line_gap,
        win_ascent,
        win_descent,
        y_max: round16(y_max),
        y_min: round16(y_min),
    }
}

/// Glyphs Windows would clip with these metrics.
pub fn clipped(project: &Project, vm: &VerticalMetrics) -> Vec<Clipped> {
    extents(project)
        .into_iter()
        .filter(|(_, _, top, bottom)| *top > f64::from(vm.win_ascent) || -*bottom > f64::from(vm.win_descent))
        .map(|(master, ch, top, bottom)| Clipped { ch, master, y_max: round16(top), y_min: round16(bottom) })
        .collect()
}

/// OS/2 weight class from a style name, e.g. "Bold Italic" → 700.
pub fn weight_from_style(style: &str) -> u16 {
    let s = style.to_ascii_lowercase().replace([' ', '-'], "");
    const NAMES: [(&str, u16); 12] = [
        ("hairline", 100),
        ("thin", 100),
        ("extralight", 200),
        ("ultralight", 200),
        ("semibold", 600),
        ("demibold", 600),
        ("extrabold", 800),
        ("ultrabold", 800),
        ("light", 300),
        ("medium", 500),
        ("bold", 700),
        ("black", 900),
    ];
    NAMES.iter().find(|(n, _)| s.contains(n)).map_or(400, |(_, w)| *w)
}

/// OS/2 width class from a wdth axis value in percent.
pub fn width_from_percent(p: f64) -> u16 {
    const STEPS: [f64; 9] = [50.0, 62.5, 75.0, 87.5, 100.0, 112.5, 125.0, 150.0, 200.0];
    let i = STEPS
        .iter()
        .enumerate()
        .min_by(|a, b| (a.1 - p).abs().total_cmp(&(b.1 - p).abs()))
        .map_or(4, |(i, _)| i);
    i as u16 + 1
}

/// OS/2 ulUnicodeRange bits (as four words) for the font's characters.
pub fn unicode_ranges(chars: impl IntoIterator<Item = char>) -> [u32; 4] {
    const RANGES: [(u32, u32, u32); 14] = [
        (0x0000, 0x007F, 0),
        (0x0080, 0x00FF, 1),
        (0x0100, 0x017F, 2),
        (0x0180, 0x024F, 3),
        (0x0300, 0x036F, 6),
        (0x2000, 0x206F, 31),
        (0x20A0, 0x20CF, 33),
        (0x2100, 0x214F, 34),
        (0x2150, 0x218F, 35),
        (0x2190, 0x21FF, 37),
        (0x1200, 0x139F, 75),
        (0x2D80, 0x2DDF, 75),
        (0xAB00, 0xAB2F, 75),
        (0xE000, 0xF8FF, 60),
    ];
    let mut bits = [0u32; 4];
    for c in chars {
        let c = c as u32;
        let bit = if c > 0xFFFF {
            if (0x1E7E0..=0x1E7FF).contains(&c) {
                Some(75)
            } else {
                Some(57)
            }
        } else {
            RANGES.iter().find(|(a, b, _)| (*a..=*b).contains(&c)).map(|r| r.2)
        };
        if let Some(b) = bit {
            bits[(b / 32) as usize] |= 1 << (b % 32);
        }
    }
    bits
}

/// Windows language id for a language tag.
pub fn windows_language(tag: &str) -> Option<u16> {
    Some(match tag.to_ascii_lowercase().as_str() {
        "en" | "en-us" => 0x0409,
        "am" | "am-et" => 0x045E,
        "ti" | "ti-et" => 0x0473,
        "ti-er" => 0x0873,
        "om" | "om-et" => 0x0472,
        _ => return None,
    })
}

/// Localized family-name records (language id, name id, text).
pub fn localized_names(localized: &BTreeMap<String, String>, style: &str) -> Vec<(u16, u16, String)> {
    let mut out = Vec::new();
    for (tag, family) in localized {
        let family = family.trim();
        let Some(lang) = windows_language(tag) else { continue };
        if family.is_empty() || lang == 0x0409 {
            continue;
        }
        out.push((lang, 1, family.to_string()));
        out.push((lang, 2, style.to_string()));
        let full = if style == "Regular" { family.to_string() } else { format!("{family} {style}") };
        out.push((lang, 4, full));
    }
    out
}
