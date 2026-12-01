//! Versions, branches and comments, and that they survive a save.

use fidel_core::defaults::geez_project;
use fidel_core::history::{diff, outline, HistoryError};
use fidel_core::*;

fn stem(x: f64) -> Vec<Contour> {
    vec![Contour::rect(0, None, Vec2::new(x, 0.0), Vec2::new(x + 80.0, 700.0))]
}

fn project() -> Project {
    let mut p = geez_project(Metrics::default());
    p.bases.get_mut("ha").unwrap().contours = stem(60.0);
    p.after_edit();
    p
}

fn round_trip(p: &Project) -> Project {
    let mut bytes = std::io::Cursor::new(Vec::new());
    kid::write(p, &mut bytes).unwrap();
    kid::read(std::io::Cursor::new(bytes.into_inner())).unwrap()
}

#[test]
fn versions_keep_what_was_drawn_and_survive_a_save() {
    let mut p = project();
    assert_eq!(p.save_version(" ", "", "t0"), Err(HistoryError::NoName("version")));
    let v1 = p.save_version("First stems", "Before contrast", "2026-12-01T10:00:00Z").unwrap();
    p.bases.get_mut("ha").unwrap().contours = stem(100.0);
    p.bases.get_mut("la").unwrap().contours = stem(50.0);
    let changes = diff(&p.version_project(v1).unwrap(), &p);
    let whats: Vec<_> = changes.iter().map(|c| (c.what.as_str(), c.how)).collect();
    assert!(whats.contains(&("base:ha", "changed")), "{whats:?}");
    assert!(whats.contains(&("base:la", "changed")), "{whats:?}");
    assert_eq!(outline(&p.version_project(v1).unwrap(), "base:ha").unwrap().0, stem(60.0));

    let back = round_trip(&p);
    assert_eq!(back.history, p.history);
    assert_eq!(back.history.versions[0].note, "Before contrast");
    assert_eq!(back.version_project(v1).unwrap().bases["ha"].contours, stem(60.0));
    // Snapshots hold no history of their own.
    assert!(back.version_project(v1).unwrap().history.versions.is_empty());
}

#[test]
fn restoring_keeps_unsaved_work_as_a_version() {
    let mut p = project();
    let v1 = p.save_version("One", "", "t1").unwrap();
    p.bases.get_mut("ha").unwrap().contours = stem(200.0);
    p.restore_version(v1, "t2").unwrap();
    assert_eq!(p.bases["ha"].contours, stem(60.0));
    assert_eq!(p.history.versions.len(), 2, "the work in progress was kept");
    let kept = p.history.versions[1].id;
    assert_eq!(p.version_project(kept).unwrap().bases["ha"].contours, stem(200.0));
    // Nothing changed since: restoring again adds no version.
    p.restore_version(kept, "t3").unwrap();
    p.restore_version(v1, "t4").unwrap();
    assert_eq!(p.history.versions.len(), 2);
}

#[test]
fn branches_hold_their_own_line_of_work() {
    let mut p = project();
    let v1 = p.save_version("Base", "", "t1").unwrap();
    p.start_branch("Rounder", Some(v1), "t2").unwrap();
    assert_eq!(p.start_branch("Rounder", None, "t2"), Err(HistoryError::BranchExists("Rounder".into())));
    p.bases.get_mut("ha").unwrap().contours = stem(300.0);
    let r1 = p.save_version("Round try", "", "t3").unwrap();
    assert_eq!(p.history.get(r1).unwrap().branch, "Rounder");
    assert_eq!(p.history.get(r1).unwrap().parent, Some(v1));

    p.switch_branch("main", "t4").unwrap();
    assert_eq!(p.bases["ha"].contours, stem(60.0));
    assert_eq!(p.history.branches(), vec!["main".to_string(), "Rounder".to_string()]);
    p.switch_branch("Rounder", "t5").unwrap();
    assert_eq!(p.bases["ha"].contours, stem(300.0));
    assert!(p.switch_branch("Nope", "t6").is_err());
    assert_eq!(round_trip(&p).history.branch, "Rounder");
}

#[test]
fn comments_are_kept_through_restores_and_saves() {
    let mut p = project();
    assert_eq!(p.add_comment("base:ha", "", "  ", "t"), None);
    let c = p.add_comment("base:ha", "", "Foot too heavy", "t1").unwrap();
    let v1 = p.save_version("One", "", "t2").unwrap();
    let d = p.add_comment("fidel:ha/kaib", "Kidus", "Check the join", "t3").unwrap();
    assert!(p.resolve_comment(c, true));
    p.restore_version(v1, "t4").unwrap();
    assert_eq!(p.comments.values().flatten().count(), 2, "comments are not rolled back");
    let back = round_trip(&p);
    assert!(back.comments["base:ha"][0].resolved);
    assert_eq!(back.comments["base:ha"][0].author, "Me");
    assert!(p.delete_comment(d));
    assert!(!p.comments.contains_key("fidel:ha/kaib"));
}
