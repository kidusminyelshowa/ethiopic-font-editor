//! AI assistance commands. API keys stay on this computer, in the app's
//! config folder, and never go to the web view.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::{err, AppState, CmdResult};

const SETTINGS_FILE: &str = "ai-settings.json";

/// Which service answers, and which model on OpenRouter.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AiSettings {
    /// "anthropic" or "openrouter".
    provider: String,
    /// The OpenRouter model id; empty uses the default.
    model: String,
}

fn config_dir(app: &AppHandle) -> CmdResult<PathBuf> {
    app.path().app_config_dir().map_err(err)
}

fn key_file(provider: &str) -> &'static str {
    if provider == "openrouter" {
        "openrouter-key.txt"
    } else {
        "anthropic-key.txt"
    }
}

fn env_var(provider: &str) -> &'static str {
    if provider == "openrouter" {
        "OPENROUTER_API_KEY"
    } else {
        "ANTHROPIC_API_KEY"
    }
}

fn saved_key(dir: &Path, provider: &str) -> Option<String> {
    std::fs::read_to_string(dir.join(key_file(provider)))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn env_key(provider: &str) -> Option<String> {
    std::env::var(env_var(provider)).ok().filter(|s| !s.trim().is_empty())
}

fn read_settings(dir: &Path) -> AiSettings {
    let mut s: AiSettings = std::fs::read_to_string(dir.join(SETTINGS_FILE))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    if s.provider != "openrouter" {
        s.provider = "anthropic".into();
    }
    s
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiStatus {
    provider: String,
    /// The model that will answer.
    model: String,
    has_key: bool,
    /// The key comes from an environment variable.
    from_env: bool,
    default_openrouter_model: &'static str,
}

#[tauri::command]
pub fn ai_status(app: AppHandle) -> CmdResult<AiStatus> {
    let dir = config_dir(&app)?;
    let s = read_settings(&dir);
    let saved = saved_key(&dir, &s.provider).is_some();
    let env = env_key(&s.provider).is_some();
    let model = if s.provider == "openrouter" {
        if s.model.trim().is_empty() {
            fidel_ai::openrouter::DEFAULT_MODEL.to_string()
        } else {
            s.model.trim().to_string()
        }
    } else {
        fidel_ai::client::MODEL.to_string()
    };
    Ok(AiStatus {
        provider: s.provider,
        model,
        has_key: saved || env,
        from_env: !saved && env,
        default_openrouter_model: fidel_ai::openrouter::DEFAULT_MODEL,
    })
}

/// Choose the provider and the OpenRouter model.
#[tauri::command]
pub fn set_ai_settings(app: AppHandle, provider: String, model: String) -> CmdResult<()> {
    let dir = config_dir(&app)?;
    std::fs::create_dir_all(&dir).map_err(err)?;
    let s = AiSettings { provider, model: model.trim().to_string() };
    std::fs::write(dir.join(SETTINGS_FILE), serde_json::to_string_pretty(&s).map_err(err)?).map_err(err)
}

/// Save a provider's key, or forget it with an empty one.
#[tauri::command]
pub fn set_ai_key(app: AppHandle, provider: String, key: String) -> CmdResult<()> {
    let dir = config_dir(&app)?;
    let path = dir.join(key_file(&provider));
    let key = key.trim();
    if key.is_empty() {
        let _ = std::fs::remove_file(&path);
        return Ok(());
    }
    std::fs::create_dir_all(&dir).map_err(err)?;
    std::fs::write(&path, key).map_err(err)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// The chosen service, ready to ask.
fn assistant(app: &AppHandle) -> CmdResult<Box<dyn fidel_ai::Ask>> {
    let dir = config_dir(app)?;
    let s = read_settings(&dir);
    let key = saved_key(&dir, &s.provider)
        .or_else(|| env_key(&s.provider))
        .ok_or_else(|| fidel_ai::AiError::NoKey.to_string())?;
    Ok(if s.provider == "openrouter" {
        Box::new(fidel_ai::OpenRouter::new(key, s.model).map_err(err)?)
    } else {
        Box::new(fidel_ai::Claude::new(key).map_err(err)?)
    })
}

/// The glyphs the model would see, with their measurements.
#[tauri::command]
pub fn ai_glyphs(state: State<'_, AppState>) -> Vec<fidel_ai::GlyphRow> {
    fidel_ai::glyph_table(&state.project())
}

/// Review the font: a PNG sheet of the drawn glyphs (base64) and the
/// glyph table go to the model; notes per character come back.
#[tauri::command]
pub async fn ai_review(
    app: AppHandle,
    state: State<'_, AppState>,
    sheet: String,
) -> CmdResult<fidel_ai::Review> {
    let ai = assistant(&app)?;
    let project = state.project().clone();
    tauri::async_runtime::spawn_blocking(move || {
        fidel_ai::tasks::review(ai.as_ref(), &project, &sheet).map_err(err)
    })
    .await
    .map_err(err)?
}

/// A drafted outline for an empty base or symbol, from a PNG of the
/// character in a reference font.
#[tauri::command]
pub async fn ai_draft(
    app: AppHandle,
    state: State<'_, AppState>,
    target: String,
    ch: String,
    reference: String,
) -> CmdResult<fidel_ai::Draft> {
    let c = ch.chars().next().ok_or("No character to draft")?;
    let ai = assistant(&app)?;
    let project = state.project().clone();
    tauri::async_runtime::spawn_blocking(move || {
        fidel_ai::draft::draft_glyph(ai.as_ref(), &project, &target, c, &reference).map_err(err)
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
    let ai = assistant(&app)?;
    let project = state.project().clone();
    tauri::async_runtime::spawn_blocking(move || {
        fidel_ai::tasks::propose_spacing(ai.as_ref(), &project, &proof, &sample).map_err(err)
    })
    .await
    .map_err(err)?
}
