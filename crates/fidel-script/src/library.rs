//! Saved scripts and plug-ins, kept in the app's folder on this computer.
//!
//! ```text
//! scripts/<name>.py              a saved script, listed in the Scripts menu
//! plugins/<id>/plugin.json       {"name", "version", "description", "kind", "entry"}
//! plugins/<id>/<entry>           the Python file it runs (main.py by default)
//! plugins/state.json             which plug-ins are off, and why
//! ```
//!
//! A plug-in is a script with a name and a place in the menu: a `script`
//! works on the whole font, a `filter` on the selected glyphs. One that
//! fails is turned off, so it cannot keep getting in the way; the manager
//! turns it back on.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum LibraryError {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("Give it a name")]
    NoName,
    #[error("No plug-in.json in that folder")]
    NotPlugin,
    #[error("plugin.json: {0}")]
    BadManifest(String),
    #[error("No plug-in called {0}")]
    NoPlugin(String),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SavedScript {
    pub name: String,
}

/// A file-safe name: letters, digits, spaces, `-` and `_`.
pub fn clean_name(name: &str) -> String {
    name.trim()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .collect::<String>()
        .trim()
        .to_string()
}

pub fn list_scripts(root: &Path) -> Vec<SavedScript> {
    let mut out: Vec<SavedScript> = std::fs::read_dir(root.join("scripts"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension()? != "py" {
                return None;
            }
            Some(SavedScript { name: p.file_stem()?.to_string_lossy().into_owned() })
        })
        .collect();
    out.sort_by_key(|s| s.name.to_lowercase());
    out
}

fn script_path(root: &Path, name: &str) -> Result<PathBuf, LibraryError> {
    let n = clean_name(name);
    if n.is_empty() {
        return Err(LibraryError::NoName);
    }
    Ok(root.join("scripts").join(format!("{n}.py")))
}

pub fn read_script(root: &Path, name: &str) -> Result<String, LibraryError> {
    Ok(std::fs::read_to_string(script_path(root, name)?)?)
}

pub fn save_script(root: &Path, name: &str, code: &str) -> Result<String, LibraryError> {
    let p = script_path(root, name)?;
    std::fs::create_dir_all(root.join("scripts"))?;
    std::fs::write(&p, code)?;
    Ok(clean_name(name))
}

pub fn delete_script(root: &Path, name: &str) -> Result<(), LibraryError> {
    Ok(std::fs::remove_file(script_path(root, name)?)?)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginKind {
    /// Works on the whole font.
    Script,
    /// Works on the selected glyphs.
    Filter,
}

#[derive(Debug, Clone, Deserialize)]
struct Manifest {
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    description: String,
    #[serde(default = "script_kind")]
    kind: PluginKind,
    #[serde(default = "main_py")]
    entry: String,
}

fn script_kind() -> PluginKind {
    PluginKind::Script
}
fn main_py() -> String {
    "main.py".into()
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Plugin {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub kind: PluginKind,
    pub enabled: bool,
    /// Why it is off, when the app turned it off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct State {
    /// Plug-ins that are off, with the reason when a failure turned them off.
    #[serde(default)]
    off: BTreeMap<String, Option<String>>,
}

fn state_path(root: &Path) -> PathBuf {
    root.join("plugins").join("state.json")
}

fn read_state(root: &Path) -> State {
    std::fs::read_to_string(state_path(root))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn write_state(root: &Path, s: &State) -> Result<(), LibraryError> {
    std::fs::create_dir_all(root.join("plugins"))?;
    std::fs::write(state_path(root), serde_json::to_string_pretty(s).unwrap_or_default())?;
    Ok(())
}

fn manifest(dir: &Path) -> Result<Manifest, LibraryError> {
    let text = std::fs::read_to_string(dir.join("plugin.json")).map_err(|_| LibraryError::NotPlugin)?;
    let m: Manifest = serde_json::from_str(&text).map_err(|e| LibraryError::BadManifest(e.to_string()))?;
    if m.name.trim().is_empty() {
        return Err(LibraryError::BadManifest("it needs a name".into()));
    }
    if m.entry.contains("..") || Path::new(&m.entry).is_absolute() {
        return Err(LibraryError::BadManifest("entry must be a file inside the plug-in".into()));
    }
    Ok(m)
}

pub fn list_plugins(root: &Path) -> Vec<Plugin> {
    let state = read_state(root);
    let mut out: Vec<Plugin> = std::fs::read_dir(root.join("plugins"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| {
            let id = e.file_name().to_string_lossy().into_owned();
            let m = manifest(&e.path()).ok()?;
            let off = state.off.get(&id);
            Some(Plugin {
                name: m.name,
                version: m.version,
                description: m.description,
                kind: m.kind,
                enabled: off.is_none(),
                problem: off.cloned().flatten(),
                id,
            })
        })
        .collect();
    out.sort_by_key(|p| p.name.to_lowercase());
    out
}

/// The code a plug-in runs, and its kind.
pub fn plugin_code(root: &Path, id: &str) -> Result<(String, PluginKind), LibraryError> {
    let dir = root.join("plugins").join(clean_name(id));
    let m = manifest(&dir).map_err(|_| LibraryError::NoPlugin(id.into()))?;
    Ok((std::fs::read_to_string(dir.join(&m.entry))?, m.kind))
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &target)?;
        } else if e.file_type()?.is_file() {
            std::fs::copy(e.path(), target)?;
        }
    }
    Ok(())
}

/// Copy a plug-in folder in, replacing an older copy. Returns its id.
pub fn install_plugin(root: &Path, from: &Path) -> Result<String, LibraryError> {
    let m = manifest(from)?;
    let id =
        clean_name(&from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(m.name.clone()));
    let id = if id.is_empty() { clean_name(&m.name) } else { id };
    if id.is_empty() {
        return Err(LibraryError::NoName);
    }
    let to = root.join("plugins").join(&id);
    if to.exists() {
        std::fs::remove_dir_all(&to)?;
    }
    copy_dir(from, &to)?;
    set_enabled(root, &id, true)?;
    Ok(id)
}

pub fn remove_plugin(root: &Path, id: &str) -> Result<(), LibraryError> {
    let dir = root.join("plugins").join(clean_name(id));
    if !dir.join("plugin.json").exists() {
        return Err(LibraryError::NoPlugin(id.into()));
    }
    std::fs::remove_dir_all(dir)?;
    let mut s = read_state(root);
    s.off.remove(id);
    write_state(root, &s)
}

pub fn set_enabled(root: &Path, id: &str, enabled: bool) -> Result<(), LibraryError> {
    let mut s = read_state(root);
    if enabled {
        s.off.remove(id);
    } else {
        s.off.insert(id.into(), None);
    }
    write_state(root, &s)
}

/// Turn a plug-in off after it failed, keeping the last line of what it said.
pub fn disable_after_failure(root: &Path, id: &str, output: &str) -> Result<(), LibraryError> {
    let last = output.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("it failed").trim();
    let mut s = read_state(root);
    s.off.insert(id.into(), Some(format!("Turned off after it failed: {last}")));
    write_state(root, &s)
}
