//! Scripts against a real Python, when there is one.

use std::time::Duration;

use fidel_core::defaults::geez_project;
use fidel_core::*;
use fidel_script::{find_python, handle, run};
use serde_json::json;

fn project() -> Project {
    let mut p = geez_project(Metrics::default());
    let ha = p.bases.get_mut("ha").unwrap();
    ha.advance_width = 600.0;
    ha.contours = vec![Contour::rect(0, Some(Part::Stem), Vec2::new(60.0, 0.0), Vec2::new(140.0, 700.0))];
    p.after_edit();
    p
}

#[test]
fn requests_answer_from_the_project() {
    let mut p = project();
    let sel = vec!["base:ha".to_string()];
    let d = handle(&mut p, &sel, "get_drawing", &json!({"target": "base:ha"})).unwrap();
    assert_eq!(d["advance"], 600.0);
    assert_eq!(handle(&mut p, &sel, "selection", &json!({})).unwrap(), json!(["base:ha"]));
    assert!(handle(&mut p, &sel, "get_drawing", &json!({"target": "ha"})).unwrap_err().contains("base:ha"));
    handle(&mut p, &sel, "set_kern", &json!({"left": "ሀ", "right": "ለ", "value": -20})).unwrap();
    assert_eq!(p.kerning.pairs.len(), 1);
    let g = handle(&mut p, &sel, "glyphs", &json!({})).unwrap();
    assert_eq!(g[0]["char"], "ሀ");
    assert_eq!(g[0]["lsb"], 60.0);
}

#[test]
fn a_script_changes_the_project_only_when_it_succeeds() {
    let Some(py) = find_python(None) else {
        eprintln!("no Python here; skipped");
        return;
    };
    let p = project();
    let ok = run(
        &py,
        "from hohe import font\nha = font.drawing('base:ha')\nfor pt in ha.points():\n    pt['x'] += 10\nha.advance = 620\nha.save()\nprint('moved', len(ha.contours), font.info['unitsPerEm'])\n",
        &p,
        &[],
        Duration::from_secs(20),
    )
    .unwrap();
    assert!(ok.ok, "{}", ok.output);
    assert_eq!(ok.output.trim(), "moved 1 1000");
    let changed = ok.project.expect("changed");
    assert_eq!(changed.bases["ha"].advance_width, 620.0);
    assert_eq!(changed.bases["ha"].contours[0].points[0].pos.x, 70.0);

    let bad = run(
        &py,
        "from hohe import font\nfont.set_kerning('ሀ', 'ለ', -5)\nraise ValueError('nope')\n",
        &p,
        &[],
        Duration::from_secs(20),
    )
    .unwrap();
    assert!(!bad.ok && bad.project.is_none());
    assert!(bad.output.contains("ValueError: nope"), "{}", bad.output);
    assert!(bad.output.contains("\"script\""), "the traceback names the script: {}", bad.output);

    let refused =
        run(&py, "from hohe import font\nfont.drawing('base:nope')\n", &p, &[], Duration::from_secs(20))
            .unwrap();
    assert!(refused.output.contains("HoheError"), "{}", refused.output);

    let slow = run(&py, "import time\ntime.sleep(5)\n", &p, &[], Duration::from_millis(500)).unwrap();
    assert!(slow.timed_out && !slow.ok);
}

#[test]
fn saved_scripts_and_plugins_live_in_the_app_folder() {
    use fidel_script::library::*;
    let root = std::env::temp_dir().join(format!("hohe-lib-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    assert!(list_scripts(&root).is_empty());
    assert_eq!(save_script(&root, "Widen/all", "print(1)").unwrap(), "Widenall");
    assert_eq!(read_script(&root, "Widenall").unwrap(), "print(1)");
    assert!(save_script(&root, " / ", "x").is_err());
    assert_eq!(list_scripts(&root), vec![SavedScript { name: "Widenall".into() }]);
    delete_script(&root, "Widenall").unwrap();

    let src = root.join("src").join("round-corners");
    std::fs::create_dir_all(&src).unwrap();
    assert!(install_plugin(&root, &src).is_err(), "no manifest");
    std::fs::write(
        src.join("plugin.json"),
        r#"{"name": "Round corners", "kind": "filter", "version": "1.0"}"#,
    )
    .unwrap();
    std::fs::write(src.join("main.py"), "print('rounding')").unwrap();
    let id = install_plugin(&root, &src).unwrap();
    assert_eq!(id, "round-corners");
    let list = list_plugins(&root);
    assert_eq!(
        (list[0].name.as_str(), list[0].kind.clone(), list[0].enabled),
        ("Round corners", PluginKind::Filter, true)
    );
    assert_eq!(plugin_code(&root, &id).unwrap().0, "print('rounding')");
    disable_after_failure(&root, &id, "Traceback\nZeroDivisionError: division by zero\n").unwrap();
    let p = &list_plugins(&root)[0];
    assert!(!p.enabled && p.problem.as_deref().unwrap().contains("ZeroDivisionError"));
    set_enabled(&root, &id, true).unwrap();
    assert!(list_plugins(&root)[0].enabled);
    remove_plugin(&root, &id).unwrap();
    assert!(list_plugins(&root).is_empty());
    std::fs::write(src.join("plugin.json"), r#"{"name": "Bad", "entry": "../x.py"}"#).unwrap();
    assert!(install_plugin(&root, &src).is_err());
    let _ = std::fs::remove_dir_all(&root);
}
