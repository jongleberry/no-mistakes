use std::path::PathBuf;

#[test]
fn named_files_infer_all_frameworks_before_projecting_rule_inputs() {
    use crate::check_runner::prepared::{prepare_with_session, PrepareFlags};
    use crate::codebase::analysis_session::AnalysisSession;
    use crate::codebase::rules::rule_selectors::RuleSelection;

    let saved = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-selectors/fixture/frameworks");
    let fixture = crate::test_support::materialize_saved_fixture(&saved);
    let root = fixture.path().canonicalize().unwrap();
    let files = ["site/pages/api/status.ts".to_string()];
    let selection = RuleSelection::default()
        .with_files(&root, Some(&files), None, None)
        .unwrap();
    let mut prepared = prepare_with_session(
        &AnalysisSession::disabled(),
        &root,
        Some(&root.join("roots.yml")),
        None,
        None,
        &selection,
        PrepareFlags {
            deadlines: false,
            allow_shrink_base: None,
        },
    )
    .unwrap();
    let inferred = &prepared.inferred_roots;
    assert_eq!(inferred.nextjs, Some(Some(root.join("site"))));
    assert_eq!(inferred.remix, Some(Some(root.join("store"))));
    assert_eq!(inferred.vitejs, Some(Some(root.join("client"))));
    let views = crate::check_discovery::discover_for_check(&root, &mut prepared, false).unwrap();
    assert_eq!(views.filesystem, [root.join(&files[0])]);
    assert_eq!(views.graph, views.filesystem);
    assert_eq!(
        prepared.visible_paths.paths_for(&root).as_slice(),
        views.filesystem
    );
}
