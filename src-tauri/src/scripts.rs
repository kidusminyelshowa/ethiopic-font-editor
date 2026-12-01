//! Python scripts, saved scripts and plug-ins.

use std::path::{Path, PathBuf};
use std::time::Duration;

use fidel_script::library::{self, Plugin, PluginKind, SavedScript};
use fidel_script::RunResult;
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::{err, AppState, CmdResult};

const TIMEOUT: Duration = Duration::from_secs(120);

fn root(app: &AppHandle) -> CmdResult<PathBuf> {
    app.path().app_config_dir().map_err(err)
}

#[derive(Serialize)]
pub struct PythonInfo {
    python: String,
    version: String,
    folder: String,
}

/// Which Python runs scripts, and where scripts and plug-ins are kept.
#[tauri::command]
pub fn python_info(app: AppHandle, python: Option<String>) -> CmdResult<Option<PythonInfo>> {
    let folder = root(&app)?.to_string_lossy().into_owned();
    Ok(fidel_script::find_python(python.as_deref()).and_then(|p| {
        let version = fidel_script::python_version(&p)?;
        Some(PythonInfo { python: p, version, folder })
    }))
}

fn run_now(
    state: &State<'_, AppState>,
    code: &str,
    selection: &[String],
    python: Option<&str>,
) -> CmdResult<RunResult> {
    let py =
        fidel_script::find_python(python).ok_or_else(|| fidel_script::ScriptError::NoPython.to_string())?;
    let project = state.project().clone();
    let mut result = fidel_script::run(&py, code, &project, selection, TIMEOUT).map_err(err)?;
    if let Some(changed) = result.project.take() {
        *state.project() = changed;
        state.mark_dirty();
    }
    Ok(result)
}

/// Run a script against the project. Its changes apply only if it succeeds.
#[tauri::command]
pub async fn run_script(
    app: AppHandle,
    code: String,
    selection: Vec<String>,
    python: Option<String>,
) -> CmdResult<RunResult> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        run_now(&state, &code, &selection, python.as_deref())
    })
    .await
    .map_err(err)?
}

#[tauri::command]
pub fn list_scripts(app: AppHandle) -> CmdResult<Vec<SavedScript>> {
    Ok(library::list_scripts(&root(&app)?))
}

#[tauri::command]
pub fn read_script(app: AppHandle, name: String) -> CmdResult<String> {
    library::read_script(&root(&app)?, &name).map_err(err)
}

#[tauri::command]
pub fn save_script(app: AppHandle, name: String, code: String) -> CmdResult<String> {
    library::save_script(&root(&app)?, &name, &code).map_err(err)
}

#[tauri::command]
pub fn delete_script(app: AppHandle, name: String) -> CmdResult<()> {
    library::delete_script(&root(&app)?, &name).map_err(err)
}

#[tauri::command]
pub fn list_plugins(app: AppHandle) -> CmdResult<Vec<Plugin>> {
    Ok(library::list_plugins(&root(&app)?))
}

#[tauri::command]
pub fn install_plugin(app: AppHandle, folder: String) -> CmdResult<Vec<Plugin>> {
    let r = root(&app)?;
    library::install_plugin(&r, Path::new(&folder)).map_err(err)?;
    Ok(library::list_plugins(&r))
}

#[tauri::command]
pub fn remove_plugin(app: AppHandle, id: String) -> CmdResult<Vec<Plugin>> {
    let r = root(&app)?;
    library::remove_plugin(&r, &id).map_err(err)?;
    Ok(library::list_plugins(&r))
}

#[tauri::command]
pub fn set_plugin_enabled(app: AppHandle, id: String, enabled: bool) -> CmdResult<Vec<Plugin>> {
    let r = root(&app)?;
    library::set_enabled(&r, &id, enabled).map_err(err)?;
    Ok(library::list_plugins(&r))
}

/// Run a plug-in: a filter gets the selection, a script the whole font. A
/// plug-in that fails is turned off.
#[tauri::command]
pub async fn run_plugin(
    app: AppHandle,
    id: String,
    selection: Vec<String>,
    python: Option<String>,
) -> CmdResult<RunResult> {
    tauri::async_runtime::spawn_blocking(move || {
        let r = root(&app)?;
        let (code, kind) = library::plugin_code(&r, &id).map_err(err)?;
        if kind == PluginKind::Filter && selection.is_empty() {
            return Err("Select the glyphs to run it on first".to_string());
        }
        let state = app.state::<AppState>();
        let result = run_now(&state, &code, &selection, python.as_deref())?;
        if !result.ok {
            library::disable_after_failure(&r, &id, &result.output).map_err(err)?;
        }
        Ok(result)
    })
    .await
    .map_err(err)?
}
