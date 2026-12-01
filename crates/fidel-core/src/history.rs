//! Named versions, branches and comments.
//!
//! A version is a whole snapshot of the project, kept as a .kid package
//! inside the project's own .kid file (`history/<id>.kid`), so any version
//! opens exactly as it was and the history travels with the file. Snapshots
//! are shared, not copied, when the project is cloned.
//!
//! Branches are named lines of versions: saving a version puts it on the
//! branch being worked on, and switching branches opens that branch's
//! latest version.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::geometry::Contour;
use crate::kid::{self, KidError};
use crate::project::Project;

pub const MAIN: &str = "main";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Version {
    pub id: u32,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// When it was saved, as the app gives it (ISO 8601).
    pub created: String,
    pub branch: String,
    /// The version this one followed on its branch, or that a branch started from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<u32>,
    #[serde(skip)]
    pub snapshot: Arc<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct History {
    pub branch: String,
    /// The version the work in progress started from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<u32>,
    pub versions: Vec<Version>,
}

impl Default for History {
    fn default() -> Self {
        History { branch: MAIN.into(), head: None, versions: Vec::new() }
    }
}

impl History {
    pub fn is_empty(&self) -> bool {
        self.versions.is_empty() && self.branch == MAIN
    }

    pub fn get(&self, id: u32) -> Option<&Version> {
        self.versions.iter().find(|v| v.id == id)
    }

    /// Branch names, main first, then in the order they were started.
    pub fn branches(&self) -> Vec<String> {
        let mut out = vec![MAIN.to_string()];
        for b in self.versions.iter().map(|v| &v.branch).chain([&self.branch]) {
            if !out.contains(b) {
                out.push(b.clone());
            }
        }
        out
    }

    fn latest_on(&self, branch: &str) -> Option<&Version> {
        self.versions.iter().rev().find(|v| v.branch == branch)
    }
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum HistoryError {
    #[error("No version {0}")]
    NoVersion(u32),
    #[error("Give the {0} a name")]
    NoName(&'static str),
    #[error("There is already a branch called {0}")]
    BranchExists(String),
    #[error("No branch called {0}")]
    NoBranch(String),
    #[error("The version could not be read: {0}")]
    Damaged(String),
}

impl From<KidError> for HistoryError {
    fn from(e: KidError) -> Self {
        HistoryError::Damaged(e.to_string())
    }
}

/// One comment on a drawing or fidel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Comment {
    pub id: u32,
    pub author: String,
    pub text: String,
    pub created: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub resolved: bool,
}

/// Comments by what they are on: `base:ha`, `symbol:uni1361`,
/// `alteration:loop5`, `fidel:ha/kaib`.
pub type Comments = BTreeMap<String, Vec<Comment>>;

/// What changed in one drawing or setting between two states of a project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    /// `base:ha`, `symbol:uni1361`, `alteration:…`, `component:…`,
    /// `alternate:…`, `fidel:ha/kaib`, or `metrics`, `kerning`, `features`,
    /// `info`, `spacing`, `design`.
    pub what: String,
    /// added, removed or changed.
    pub how: &'static str,
}

fn compare<T: PartialEq>(
    out: &mut Vec<Change>,
    kind: &str,
    old: &BTreeMap<String, T>,
    new: &BTreeMap<String, T>,
) {
    for (id, o) in old {
        match new.get(id) {
            None => out.push(Change { what: format!("{kind}:{id}"), how: "removed" }),
            Some(n) if n != o => out.push(Change { what: format!("{kind}:{id}"), how: "changed" }),
            _ => {}
        }
    }
    for id in new.keys().filter(|id| !old.contains_key(*id)) {
        out.push(Change { what: format!("{kind}:{id}"), how: "added" });
    }
}

/// What differs between `old` and `new`: drawings first, then fidel states,
/// then whole-font settings.
pub fn diff(old: &Project, new: &Project) -> Vec<Change> {
    let mut out = Vec::new();
    compare(&mut out, "base", &old.bases, &new.bases);
    compare(&mut out, "symbol", &old.symbols, &new.symbols);
    compare(&mut out, "alteration", &old.alterations, &new.alterations);
    compare(&mut out, "component", &old.components, &new.components);
    compare(&mut out, "alternate", &old.alternates, &new.alternates);
    let fidels = |p: &Project| -> BTreeMap<String, String> {
        p.families
            .values()
            .flat_map(|f| {
                f.fidels.iter().map(move |(order, fi)| {
                    (
                        format!(
                            "{}/{}",
                            f.id,
                            serde_json::to_value(order)
                                .ok()
                                .and_then(|v| v.as_str().map(String::from))
                                .unwrap_or_default()
                        ),
                        serde_json::to_string(&fi.state).unwrap_or_default(),
                    )
                })
            })
            .collect()
    };
    compare(&mut out, "fidel", &fidels(old), &fidels(new));
    let mut setting = |what: &str, same: bool| {
        if !same {
            out.push(Change { what: what.into(), how: "changed" });
        }
    };
    setting("metrics", old.metrics == new.metrics && old.order_rules == new.order_rules);
    setting("info", old.info == new.info);
    setting("kerning", old.kerning == new.kerning);
    setting("features", old.features == new.features);
    setting("spacing", old.spacing == new.spacing);
    setting("design", old.design == new.design);
    out
}

/// The outline of a drawing (`base:ha`, `symbol:…`, `alteration:…`,
/// `component:…`, `alternate:…`), or nothing when the project lacks it.
pub fn outline(p: &Project, what: &str) -> Option<(Vec<Contour>, f64)> {
    let (kind, id) = what.split_once(':')?;
    match kind {
        "base" => p.bases.get(id).map(|b| (b.contours.clone(), b.advance_width)),
        "symbol" => p.symbols.get(id).map(|s| (p.symbol_outline(id), s.advance_width)),
        "alteration" => p.alterations.get(id).map(|a| (a.contours.clone(), 0.0)),
        "component" => p.components.get(id).map(|c| (c.contours.clone(), 0.0)),
        "alternate" => p.alternates.get(id).map(|a| (a.contours.clone(), a.advance_width)),
        _ => None,
    }
}

impl Project {
    fn snapshot(&self) -> Result<Arc<Vec<u8>>, HistoryError> {
        let mut clean = self.clone();
        clean.history = History::default();
        let mut bytes = std::io::Cursor::new(Vec::new());
        kid::write(&clean, &mut bytes)?;
        Ok(Arc::new(bytes.into_inner()))
    }

    /// The project as it was at a version, without history.
    pub fn version_project(&self, id: u32) -> Result<Project, HistoryError> {
        let v = self.history.get(id).ok_or(HistoryError::NoVersion(id))?;
        Ok(kid::read(std::io::Cursor::new(v.snapshot.as_slice()))?)
    }

    /// Save the project as it is now as a version on the current branch.
    pub fn save_version(&mut self, name: &str, note: &str, created: &str) -> Result<u32, HistoryError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(HistoryError::NoName("version"));
        }
        let snapshot = self.snapshot()?;
        let id = self.history.versions.iter().map(|v| v.id).max().unwrap_or(0) + 1;
        let parent = self.history.head;
        self.history.versions.push(Version {
            id,
            name: name.into(),
            note: note.trim().into(),
            created: created.into(),
            branch: self.history.branch.clone(),
            parent,
            snapshot,
        });
        self.history.head = Some(id);
        Ok(id)
    }

    /// Whether anything differs from the version the work started from (or,
    /// with no versions, whether there is anything at all to keep).
    pub fn changed_since_head(&self) -> bool {
        match self.history.head.and_then(|h| self.version_project(h).ok()) {
            Some(old) => !diff(&old, self).is_empty(),
            None => true,
        }
    }

    /// Put the drawings and settings of a version back. Unsaved work is kept
    /// as a version first; history and comments stay as they are.
    pub fn restore_version(&mut self, id: u32, created: &str) -> Result<(), HistoryError> {
        let old = self.version_project(id)?;
        if self.changed_since_head() {
            self.save_version("Before restoring", "", created)?;
        }
        self.replace_with(old);
        self.history.head = Some(id);
        Ok(())
    }

    fn replace_with(&mut self, old: Project) {
        let history = std::mem::take(&mut self.history);
        let comments = std::mem::take(&mut self.comments);
        *self = old;
        self.history = history;
        self.comments = comments;
        self.after_edit();
    }

    /// Start a branch from a version (or from the work in progress) and
    /// switch to it.
    pub fn start_branch(&mut self, name: &str, from: Option<u32>, created: &str) -> Result<(), HistoryError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(HistoryError::NoName("branch"));
        }
        if self.history.branches().iter().any(|b| b == name) {
            return Err(HistoryError::BranchExists(name.into()));
        }
        if let Some(id) = from {
            let old = self.version_project(id)?;
            if self.changed_since_head() {
                self.save_version("Before branching", "", created)?;
            }
            self.replace_with(old);
            self.history.head = Some(id);
        }
        self.history.branch = name.into();
        Ok(())
    }

    /// Switch to another branch, opening its latest version. Unsaved work is
    /// kept as a version on the branch being left.
    pub fn switch_branch(&mut self, name: &str, created: &str) -> Result<(), HistoryError> {
        if !self.history.branches().iter().any(|b| b == name) {
            return Err(HistoryError::NoBranch(name.into()));
        }
        if name == self.history.branch {
            return Ok(());
        }
        if self.changed_since_head() {
            self.save_version("Before switching branch", "", created)?;
        }
        let latest = self.history.latest_on(name).map(|v| v.id);
        if let Some(id) = latest {
            let old = self.version_project(id)?;
            self.replace_with(old);
        }
        self.history.head = latest;
        self.history.branch = name.into();
        Ok(())
    }

    /// Add a comment; returns its id.
    pub fn add_comment(&mut self, on: &str, author: &str, text: &str, created: &str) -> Option<u32> {
        let text = text.trim();
        if text.is_empty() || on.is_empty() {
            return None;
        }
        let id = self.comments.values().flatten().map(|c| c.id).max().unwrap_or(0) + 1;
        let author = if author.trim().is_empty() { "Me" } else { author.trim() };
        self.comments.entry(on.into()).or_default().push(Comment {
            id,
            author: author.into(),
            text: text.into(),
            created: created.into(),
            resolved: false,
        });
        Some(id)
    }

    /// Resolve (or reopen) a comment.
    pub fn resolve_comment(&mut self, id: u32, resolved: bool) -> bool {
        let Some(c) = self.comments.values_mut().flatten().find(|c| c.id == id) else {
            return false;
        };
        c.resolved = resolved;
        true
    }

    /// Delete a comment.
    pub fn delete_comment(&mut self, id: u32) -> bool {
        let mut found = false;
        for list in self.comments.values_mut() {
            let n = list.len();
            list.retain(|c| c.id != id);
            found |= list.len() != n;
        }
        self.comments.retain(|_, l| !l.is_empty());
        found
    }
}
