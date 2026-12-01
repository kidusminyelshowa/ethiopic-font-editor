//! Python scripting. A script runs in the designer's own Python, with the
//! `hohe` module on its path; the module asks for things over stdin and
//! stdout, and this side answers from a copy of the project. The copy
//! replaces the project only when the script ends without an error, so a
//! failed script changes nothing.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use fidel_core::project::DrawingTarget;
use fidel_core::{Contour, Project};
use serde::Serialize;
use serde_json::{json, Value};

/// The module scripts import.
pub const HOHE_PY: &str = include_str!("hohe.py");
pub mod library;

const MARK: &str = "\u{1e}HOHE ";

#[derive(Debug, thiserror::Error)]
pub enum ScriptError {
    #[error("Python was not found. Install Python 3, or set its path in the Scripts panel.")]
    NoPython,
    #[error("Could not start the script: {0}")]
    Start(String),
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunResult {
    /// What the script printed, and the traceback when it failed.
    pub output: String,
    pub ok: bool,
    pub timed_out: bool,
    /// Whether the project changed; the changed project is in `project`.
    pub changed: bool,
    #[serde(skip)]
    pub project: Option<Project>,
}

/// The first of `python3`, `python` and `py` that runs, or the one given.
pub fn find_python(preferred: Option<&str>) -> Option<String> {
    let candidates: Vec<&str> = match preferred.map(str::trim).filter(|p| !p.is_empty()) {
        Some(p) => vec![p],
        None => vec!["python3", "python", "py"],
    };
    candidates.into_iter().find(|c| python_version(c).is_some()).map(String::from)
}

/// "Python 3.12.1", when `python` is Python 3.
pub fn python_version(python: &str) -> Option<String> {
    let out = Command::new(python).arg("--version").stdin(Stdio::null()).output().ok()?;
    let text = String::from_utf8_lossy(if out.stdout.is_empty() { &out.stderr } else { &out.stdout })
        .trim()
        .to_string();
    text.starts_with("Python 3").then_some(text)
}

fn target(key: &str) -> Result<DrawingTarget, String> {
    let (kind, id) =
        key.split_once(':').ok_or_else(|| format!("“{key}” is not a drawing key like base:ha"))?;
    serde_json::from_value(json!({"kind": kind, "id": id}))
        .map_err(|_| format!("No kind of drawing called {kind}"))
}

fn arg<T: serde::de::DeserializeOwned>(args: &Value, k: &str) -> Result<T, String> {
    serde_json::from_value(args.get(k).cloned().unwrap_or(Value::Null)).map_err(|e| format!("{k}: {e}"))
}

/// Answer one request from the `hohe` module.
pub fn handle(project: &mut Project, selection: &[String], op: &str, args: &Value) -> Result<Value, String> {
    let s = |e: &dyn std::fmt::Display| e.to_string();
    Ok(match op {
        "info" => json!({
            "family": project.info.family_name,
            "unitsPerEm": project.metrics.units_per_em,
            "paTop": project.metrics.pa_top,
            "paBottom": project.metrics.pa_bottom,
        }),
        "glyphs" => Value::Array(
            glyph_rows(project)
                .into_iter()
                .map(|(ch, target, advance, lsb, rsb)| json!({"char": ch.to_string(), "target": target, "advance": advance, "lsb": lsb, "rsb": rsb}))
                .collect(),
        ),
        "list" => {
            let kind: String = arg(args, "kind")?;
            let ids: Vec<&String> = match kind.as_str() {
                "base" => project.bases.keys().collect(),
                "symbol" => project.symbols.keys().collect(),
                "alteration" => project.alterations.keys().collect(),
                "component" => project.components.keys().collect(),
                other => return Err(format!("No kind of drawing called {other}")),
            };
            json!(ids)
        }
        "get_drawing" => {
            let t = target(&arg::<String>(args, "target")?)?;
            let contours = project.drawing(&t).map_err(|e| s(&e))?.to_vec();
            let advance = match &t {
                DrawingTarget::Base(id) => project.bases.get(id).map(|b| b.advance_width),
                DrawingTarget::Symbol(id) => project.symbols.get(id).map(|b| b.advance_width),
                _ => None,
            };
            json!({"contours": contours, "advance": advance})
        }
        "set_drawing" => {
            let t = target(&arg::<String>(args, "target")?)?;
            let contours: Vec<Contour> = arg(args, "contours")?;
            project.set_drawing(&t, contours).map_err(|e| s(&e))?;
            Value::Null
        }
        "set_advance" => {
            let t = target(&arg::<String>(args, "target")?)?;
            let w: f64 = arg(args, "advance")?;
            let w = w.max(0.0);
            match &t {
                DrawingTarget::Base(id) => project.bases.get_mut(id).ok_or("No such base")?.advance_width = w,
                DrawingTarget::Symbol(id) => project.symbols.get_mut(id).ok_or("No such symbol")?.advance_width = w,
                _ => return Err("Only bases and symbols have their own advance".into()),
            }
            project.after_edit();
            Value::Null
        }
        "selection" => json!(selection),
        "kerning" => json!(project.kerning.pairs.iter().map(|p| json!([p.left, p.right, p.value])).collect::<Vec<_>>()),
        "set_kern" => {
            let (l, r): (String, String) = (arg(args, "left")?, arg(args, "right")?);
            let v: Option<i32> = arg(args, "value")?;
            project.kerning.set_pair(&l, &r, v).map_err(|e| s(&e))?;
            Value::Null
        }
        "set_metrics" => {
            if let Some(v) = arg::<Option<f64>>(args, "pa_top")? {
                project.metrics.pa_top = v;
            }
            if let Some(v) = arg::<Option<f64>>(args, "pa_bottom")? {
                project.metrics.pa_bottom = v;
            }
            project.after_edit();
            Value::Null
        }
        other => return Err(format!("Unknown request {other}")),
    })
}

/// Drawn bases (as their first-order fidel) and symbols with advance and
/// sidebearings.
fn glyph_rows(project: &Project) -> Vec<(char, String, f64, f64, f64)> {
    use fidel_core::geometry::bounds_of;
    let mut rows = Vec::new();
    let first = project.resolve_order(fidel_core::Order::Giiz);
    for f in &first {
        let (Some(ch), Some(fam)) = (f.codepoint, project.families.get(&f.family)) else { continue };
        if let Some(r) = bounds_of(f.contours.iter().map(|c| &c.contour).filter(|c| !c.open)) {
            rows.push((
                ch,
                format!("base:{}", fam.base),
                f.advance_width,
                r.min.x,
                f.advance_width - r.max.x,
            ));
        }
    }
    for s in project.symbols.values() {
        let outline = project.symbol_outline(&s.id);
        if let Some(r) = bounds_of(outline.iter().filter(|c| !c.open)) {
            let adv = project.symbol_advance(&s.id);
            rows.push((s.codepoint, format!("symbol:{}", s.id), adv, r.min.x, adv - r.max.x));
        }
    }
    rows.sort_by_key(|r| r.0);
    rows.dedup_by_key(|r| r.0);
    rows
}

enum Event {
    Line(String),
    Done,
}

fn workdir() -> std::io::Result<PathBuf> {
    let dir = std::env::temp_dir().join(format!("hohe-scripts-{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("hohe.py"), HOHE_PY)?;
    Ok(dir)
}

/// Run `code` with `python` against a copy of `project`.
pub fn run(
    python: &str,
    code: &str,
    project: &Project,
    selection: &[String],
    timeout: Duration,
) -> Result<RunResult, ScriptError> {
    let dir = workdir().map_err(|e| ScriptError::Start(e.to_string()))?;
    let script = dir
        .join(format!("script-{}.py", Instant::now().elapsed().as_nanos() ^ u128::from(std::process::id())));
    std::fs::write(&script, code).map_err(|e| ScriptError::Start(e.to_string()))?;
    let result = run_file(python, &dir, &script, project, selection, timeout);
    let _ = std::fs::remove_file(&script);
    result
}

fn py_str(p: &Path) -> String {
    serde_json::to_string(&p.to_string_lossy()).unwrap_or_default()
}

fn run_file(
    python: &str,
    dir: &Path,
    script: &Path,
    project: &Project,
    selection: &[String],
    timeout: Duration,
) -> Result<RunResult, ScriptError> {
    let boot = format!(
        "import sys; sys.path.insert(0, {}); import hohe; hohe._run({})",
        py_str(dir),
        py_str(script)
    );
    let mut child = Command::new(python)
        .args(["-u", "-c", &boot])
        .env("PYTHONIOENCODING", "utf-8")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                ScriptError::NoPython
            } else {
                ScriptError::Start(e.to_string())
            }
        })?;
    let mut stdin = child.stdin.take().expect("piped");
    let stdout = child.stdout.take().expect("piped");
    let mut stderr = child.stderr.take().expect("piped");
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            match line {
                Ok(l) => {
                    if tx.send(Event::Line(l)).is_err() {
                        return;
                    }
                }
                Err(_) => break,
            }
        }
        let _ = tx.send(Event::Done);
    });
    let err_reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = stderr.read_to_string(&mut s);
        s
    });

    let mut copy = project.clone();
    let mut output = String::new();
    let deadline = Instant::now() + timeout;
    let mut timed_out = false;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left) {
            Ok(Event::Line(l)) => match l.strip_prefix(MARK) {
                Some(req) => {
                    let req: Value = serde_json::from_str(req).unwrap_or(Value::Null);
                    let op = req["op"].as_str().unwrap_or_default();
                    let reply = match handle(&mut copy, selection, op, &req["args"]) {
                        Ok(v) => json!({"ok": v}),
                        Err(e) => json!({"error": e}),
                    };
                    if writeln!(stdin, "{reply}").and_then(|_| stdin.flush()).is_err() {
                        break;
                    }
                }
                None => {
                    output.push_str(&l);
                    output.push('\n');
                }
            },
            Ok(Event::Done) => break,
            Err(_) => {
                timed_out = true;
                let _ = child.kill();
                break;
            }
        }
    }
    drop(stdin);
    let status = child.wait().map_err(|e| ScriptError::Start(e.to_string()))?;
    let errors = err_reader.join().unwrap_or_default();
    // Tracebacks name the temporary file; show it as the script.
    let errors = errors.replace(&script.to_string_lossy().to_string(), "script");
    output.push_str(&errors);
    if timed_out {
        output.push_str(&format!("Stopped after {} seconds.\n", timeout.as_secs()));
    }
    let ok = status.success() && !timed_out;
    let changed = ok && copy != *project;
    Ok(RunResult { output, ok, timed_out, changed, project: (ok && changed).then_some(copy) })
}
