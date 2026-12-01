//! A whole-font check before release: outlines, coverage, codepoints,
//! widths, names, line spacing, features and master compatibility.

use std::collections::BTreeMap;

use fidel_core::charset::Language;
use fidel_core::order::Order;
use fidel_core::{Contour, Project};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

/// The glyph to open for an item.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum QaTarget {
    Fidel { family: String, order: Order },
    Symbol { id: String },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QaItem {
    pub severity: Severity,
    /// outline, coverage, codepoint, width, naming, metrics, features, masters
    pub category: &'static str,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ch: Option<char>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<QaTarget>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QaReport {
    pub items: Vec<QaItem>,
    pub errors: usize,
    pub warnings: usize,
}

fn targets(project: &Project) -> BTreeMap<char, QaTarget> {
    let mut out = BTreeMap::new();
    for &o in Order::ALL.iter().chain(Order::EXTRA.iter()) {
        for f in project.resolve_order(o) {
            if let Some(c) = f.codepoint {
                out.entry(c).or_insert(QaTarget::Fidel { family: f.family.clone(), order: o });
            }
        }
    }
    for s in project.symbols.values() {
        out.insert(s.codepoint, QaTarget::Symbol { id: s.id.clone() });
    }
    out
}

fn sample(chars: &[char]) -> String {
    let mut s: String = chars.iter().take(12).flat_map(|c| [*c, ' ']).collect();
    s.pop();
    if chars.len() > 12 {
        s.push_str(" …");
    }
    s
}

pub fn report(project: &Project, family_name: &str) -> QaReport {
    let to = targets(project);
    let mut items = Vec::new();
    let mut push = |severity, category, message: String, ch: Option<char>| {
        let target = ch.and_then(|c| to.get(&c).cloned());
        items.push(QaItem { severity, category, message, ch, target });
    };

    // Outlines and widths, in every master.
    let items_now = crate::collect_items(project);
    let mut widths: Vec<f64> = Vec::new();
    for i in 0..project.master_count() {
        let p = project.master_project(i);
        let master = p.design.masters.get(i).map(|m| format!(" in {}", m.name)).unwrap_or_default();
        for (ch, outline, advance) in crate::collect_items(&p) {
            let closed: Vec<&Contour> = outline.iter().filter(|c| !c.open && c.points.len() >= 2).collect();
            if closed.is_empty() {
                continue;
            }
            for c in &closed {
                if let Err(e) = c.validate() {
                    push(Severity::Error, "outline", format!("{ch}: {e:?}{master}"), Some(ch));
                    break;
                }
            }
            if outline.iter().any(|c| c.open) {
                push(
                    Severity::Info,
                    "outline",
                    format!("{ch}: open paths are left out of the font{master}"),
                    Some(ch),
                );
            }
            if crate::simple_glyph(&closed).is_err() {
                push(
                    Severity::Error,
                    "outline",
                    format!("{ch}: the outline cannot be written{master}"),
                    Some(ch),
                );
            }
            if advance <= 0.0 {
                push(Severity::Error, "width", format!("{ch}: has ink but no width{master}"), Some(ch));
            } else if let Some(r) = fidel_core::geometry::bounds_of(closed.iter().copied()) {
                if r.max.x - r.min.x > advance * 1.5 {
                    push(
                        Severity::Warning,
                        "width",
                        format!("{ch}: ink is much wider than the advance{master}"),
                        Some(ch),
                    );
                }
            }
            if i == 0 {
                widths.push(advance);
            }
        }
    }
    // Widths far from the rest, in the first master.
    if widths.len() >= 8 {
        let mut sorted = widths.clone();
        sorted.sort_by(f64::total_cmp);
        let median = sorted[sorted.len() / 2];
        for (ch, outline, advance) in &items_now {
            let drawn = outline.iter().any(|c| !c.open && c.points.len() >= 2);
            if drawn && (*advance > median * 2.5 || *advance < median * 0.25) {
                push(
                    Severity::Warning,
                    "width",
                    format!("{ch}: width {advance:.0} is far from the usual {median:.0}"),
                    Some(*ch),
                );
            }
        }
    }

    // Coverage by language.
    let exported = crate::exported_chars(project);
    for lang in Language::ALL {
        let missing: Vec<char> = fidel_core::charset::entries()
            .map(|e| e.cp)
            .filter(|c| lang.contains(*c) && !exported.contains(c))
            .collect();
        if !missing.is_empty() {
            let total = lang.count();
            push(
                Severity::Info,
                "coverage",
                format!("{}: {} of {total} missing: {}", lang.name(), missing.len(), sample(&missing)),
                missing.first().copied(),
            );
        }
    }
    let empty: Vec<char> = items_now
        .iter()
        .filter(|(c, o, _)| {
            !o.is_empty() && !o.iter().any(|c| !c.open && c.points.len() >= 2) && to.contains_key(c)
        })
        .map(|(c, ..)| *c)
        .collect();
    if !empty.is_empty() {
        push(
            Severity::Warning,
            "outline",
            format!("Only open paths, left out: {}", sample(&empty)),
            empty.first().copied(),
        );
    }

    // Codepoints.
    for (c, names) in project.duplicate_codepoints() {
        push(
            Severity::Error,
            "codepoint",
            format!("U+{:04X} is used by {}", c as u32, names.join(", ")),
            Some(c),
        );
    }

    // Naming.
    let fi = &project.info;
    if family_name.trim().is_empty() {
        push(Severity::Error, "naming", "The font has no family name".into(), None);
    } else if family_name.chars().count() > 31 {
        push(
            Severity::Warning,
            "naming",
            "Family names over 31 letters are cut off in some menus".into(),
            None,
        );
    }
    if family_name.chars().any(|c| !c.is_ascii()) {
        push(
            Severity::Warning,
            "naming",
            "Write the family name in Latin letters; add the Amharic name under Names".into(),
            None,
        );
    }
    if fi.vendor_id.trim().is_empty() {
        push(Severity::Info, "naming", "No vendor ID; NONE is written".into(), None);
    }
    if fi.copyright.trim().is_empty() {
        push(Severity::Warning, "naming", "No copyright notice".into(), None);
    }
    if fi.license.trim().is_empty() && fi.license_url.trim().is_empty() {
        push(Severity::Info, "naming", "No license".into(), None);
    }

    // Line spacing.
    let vm = crate::info::vertical_metrics(project);
    let clipped = crate::info::clipped(project, &vm);
    let mut seen = Vec::new();
    for c in clipped {
        if !seen.contains(&c.ch) {
            seen.push(c.ch);
            push(
                Severity::Warning,
                "metrics",
                format!("{}: Windows cuts off ink ({} to {}) in {}", c.ch, c.y_min, c.y_max, c.master),
                Some(c.ch),
            );
        }
    }

    // Features.
    if let Err(msgs) = crate::features::check(project) {
        for m in msgs.into_iter().filter(|m| m.error) {
            let at = m.line.map(|l| format!("line {l}: ")).unwrap_or_default();
            push(Severity::Error, "features", format!("{at}{}", m.message), None);
        }
    }

    // Masters.
    for inc in project.compatibility() {
        push(
            Severity::Warning,
            "masters",
            format!("{} does not match in {}; the default is used", inc.drawing, inc.masters.join(", ")),
            None,
        );
    }

    items.sort_by_key(|i| i.severity);
    let errors = items.iter().filter(|i| i.severity == Severity::Error).count();
    let warnings = items.iter().filter(|i| i.severity == Severity::Warning).count();
    QaReport { items, errors, warnings }
}
