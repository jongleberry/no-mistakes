use super::super::GraphFiles;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_resolver::VisiblePathLookup;
use std::path::Path;
use std::sync::Arc;

fn discovery(root: &Path, linked: &Path) -> GraphFiles {
    let mut files = GraphFiles::from_files(vec![root.join("main.ts")]);
    files.set_deferred_skipped_candidates(root, Arc::new(vec![linked.to_owned()]), vec![], true);
    files
}

#[test]
fn real_path_finds_a_link_admitted_after_preparation() {
    let root = crate::test_support::fixture_root("linked-admission");
    let linked = root.join("fixtures/value.ts");
    let real = root.join("lib/value.ts");
    let files = discovery(&root, &linked);
    let session = AnalysisSession::disabled();
    let tiers = files.get_or_init_tiers(&session);
    tiers.reachable_visible(&session);
    assert_eq!(files.reachable_visible_path(&real), Some(linked.as_path()));
    let admitted = tiers
        .ordinary
        .with_admitted_files(std::slice::from_ref(&linked), |_| false);
    assert_eq!(admitted.visible_path(&real), Some(linked.as_path()));
    assert!(admitted.normalized_visible().contains(&linked));
    assert!(!tiers.ordinary.normalized_visible().contains(&real));
}

#[test]
fn projection_excludes_fallback_paths_from_prepared_ordinary_membership() {
    let root = crate::test_support::fixture_root("linked-admission");
    let linked = root.join("fixtures/value.ts");
    let files = discovery(&root, &linked);
    let session = AnalysisSession::disabled();
    files.get_or_init_tiers(&session);
    let mut project = GraphFiles::from_files(vec![root.join("main.ts"), linked.clone()]);
    assert!(project.normalized_visible().contains(&linked));
    project.project_skipped_imports(&files, &session);
    assert!(!project.ordinary().contains_visible(&linked));
    assert!(!project.ordinary().normalized_visible().contains(&linked));
    assert!(project.normalized_visible().contains(&linked));
}
