//! Versions, branches and comments, for the History panel and the
//! comments in the inspector.

use fidel_core::history::{diff, outline, Change, Comments, Version};
use serde::Serialize;
use tauri::State;

use crate::{err, AppState, CmdResult};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryView {
    branch: String,
    head: Option<u32>,
    branches: Vec<String>,
    /// Newest first.
    versions: Vec<Version>,
    /// Whether the work differs from the version it started from.
    unsaved: bool,
}

fn view(state: &State<'_, AppState>) -> HistoryView {
    let p = state.project();
    let h = &p.history;
    HistoryView {
        branch: h.branch.clone(),
        head: h.head,
        branches: h.branches(),
        versions: h.versions.iter().rev().cloned().collect(),
        unsaved: p.changed_since_head(),
    }
}

fn change(
    state: &State<'_, AppState>,
    f: impl FnOnce(&mut fidel_core::Project) -> Result<(), fidel_core::history::HistoryError>,
) -> CmdResult<HistoryView> {
    f(&mut state.project()).map_err(err)?;
    state.mark_dirty();
    Ok(view(state))
}

#[tauri::command]
pub fn history(state: State<'_, AppState>) -> HistoryView {
    view(&state)
}

#[tauri::command]
pub fn save_version(
    state: State<'_, AppState>,
    name: String,
    note: String,
    created: String,
) -> CmdResult<HistoryView> {
    change(&state, |p| p.save_version(&name, &note, &created).map(|_| ()))
}

#[tauri::command]
pub fn restore_version(state: State<'_, AppState>, id: u32, created: String) -> CmdResult<HistoryView> {
    change(&state, |p| p.restore_version(id, &created))
}

#[tauri::command]
pub fn start_branch(
    state: State<'_, AppState>,
    name: String,
    from: Option<u32>,
    created: String,
) -> CmdResult<HistoryView> {
    change(&state, |p| p.start_branch(&name, from, &created))
}

#[tauri::command]
pub fn switch_branch(state: State<'_, AppState>, name: String, created: String) -> CmdResult<HistoryView> {
    change(&state, |p| p.switch_branch(&name, &created))
}

/// What changed from a version to the work now.
#[tauri::command]
pub fn version_diff(state: State<'_, AppState>, id: u32) -> CmdResult<Vec<Change>> {
    let p = state.project();
    let old = p.version_project(id).map_err(err)?;
    Ok(diff(&old, &p))
}

#[derive(Serialize)]
pub struct Shape {
    path: String,
    advance: f64,
}

#[derive(Serialize)]
pub struct Outlines {
    old: Option<Shape>,
    new: Option<Shape>,
}

/// A drawing at a version and now, as y-up path data.
#[tauri::command]
pub fn version_outlines(state: State<'_, AppState>, id: u32, what: String) -> CmdResult<Outlines> {
    let p = state.project();
    let old = p.version_project(id).map_err(err)?;
    let shape = |o: Option<(Vec<fidel_core::Contour>, f64)>| {
        o.map(|(c, advance)| Shape { path: fidel_core::svg_path(&c), advance })
    };
    Ok(Outlines { old: shape(outline(&old, &what)), new: shape(outline(&p, &what)) })
}

#[tauri::command]
pub fn comments(state: State<'_, AppState>) -> Comments {
    state.project().comments.clone()
}

#[tauri::command]
pub fn add_comment(
    state: State<'_, AppState>,
    on: String,
    author: String,
    text: String,
    created: String,
) -> CmdResult<Comments> {
    let mut p = state.project();
    p.add_comment(&on, &author, &text, &created).ok_or("Write something first")?;
    drop(p);
    state.mark_dirty();
    Ok(state.project().comments.clone())
}

#[tauri::command]
pub fn resolve_comment(state: State<'_, AppState>, id: u32, resolved: bool) -> Comments {
    state.project().resolve_comment(id, resolved);
    state.mark_dirty();
    state.project().comments.clone()
}

#[tauri::command]
pub fn delete_comment(state: State<'_, AppState>, id: u32) -> Comments {
    state.project().delete_comment(id);
    state.mark_dirty();
    state.project().comments.clone()
}
