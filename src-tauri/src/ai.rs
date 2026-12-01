//! AI assistance commands. The API key stays on this computer, in the
//! app's config folder, and never goes to the web view.

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::{err, AppState, CmdResult};

const KEY_FILE: &str = "anthropic-key.txt";

fn key_path(app: &AppHandle) -> CmdResult<PathBuf> {
    Ok(app.path().app_config_dir().map_err(err)?.join(KEY_FILE))
}

fn read_key(path: &Path) -> Option<String> {
    let saved = std::fs::read_to_string(path).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    saved.or_else(|| std::env::var("ANTHROPIC_API_KEY").ok().filter(|s| !s.trim().is_empty()))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiStatus {
    has_key: bool,
    /// The key comes from the ANTHROPIC_API_KEY environment variable.
    from_env: bool,
    model: &'static str,
}

#[tauri::command]
pub fn ai_status(app: AppHandle) -> CmdResult<AiStatus> {
    let path = key_path(&app)?;
    let saved = path.exists();
    Ok(AiStatus {
        has_key: read_key(&path).is_some(),
        from_env: !saved && read_key(&path).is_some(),
        model: fidel_ai::client::MODEL,
    })
}

/// Save the key, or forget it with an empty one.
#[tauri::command]
pub fn set_ai_key(app: AppHandle, key: String) -> CmdResult<()> {
    let path = key_path(&app)?;
    let key = key.trim();
    if key.is_empty() {
        let _ = std::fs::remove_file(&path);
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(err)?;
    }
    std::fs::write(&path, key).map_err(err)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// The glyphs Claude would see, with their measurements.
#[tauri::command]
pub fn ai_glyphs(state: State<'_, AppState>) -> Vec<fidel_ai::GlyphRow> {
    fidel_ai::glyph_table(&state.project())
}

fn claude(app: &AppHandle) -> CmdResult<fidel_ai::Claude> {
    let key = read_key(&key_path(app)?).ok_or_else(|| fidel_ai::AiError::NoKey.to_string())?;
    fidel_ai::Claude::new(key).map_err(err)
}

/// Review the font: a PNG sheet of the drawn glyphs (base64) and the
/// glyph table go to Claude; notes per character come back.
#[tauri::command]
pub async fn ai_review(
    app: AppHandle,
    state: State<'_, AppState>,
    sheet: String,
) -> CmdResult<fidel_ai::Review> {
    let claude = claude(&app)?;
    let project = state.project().clone();
    tauri::async_runtime::spawn_blocking(move || {
        fidel_ai::tasks::review(&claude, &project, &sheet).map_err(err)
    })
    .await
    .map_err(err)?
}

/// Spacing and kerning proposals from a PNG of text set in the font.
#[tauri::command]
pub async fn ai_spacing(
    app: AppHandle,
    state: State<'_, AppState>,
    proof: String,
    sample: String,
) -> CmdResult<fidel_ai::Proposals> {
    let claude = claude(&app)?;
    let project = state.project().clone();
    tauri::async_runtime::spawn_blocking(move || {
        fidel_ai::tasks::propose_spacing(&claude, &project, &proof, &sample).map_err(err)
    })
    .await
    .map_err(err)?
}
