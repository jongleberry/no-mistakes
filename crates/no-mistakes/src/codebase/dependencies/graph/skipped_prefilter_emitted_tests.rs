use super::perf_tests::prepare_reverse_files;
use std::path::Path;

#[test]
fn emitted_prefilter_ignores_non_emitting_sibling_imports() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/emitted-test-sources/prefilter-mixed");
    let _copy = crate::test_support::materialize_saved_fixture(&source);
    let root = crate::codebase::ts_resolver::normalize_path(&_copy.path().canonicalize().unwrap());
    crate::test_support::git_init(&root);
    crate::test_support::git_add_all(&root);
    let (mut files, catalog, workspace, _sources, facts, observer, session) =
        prepare_reverse_files(&root);
    files.set_emitted_outputs(&catalog);
    assert!(!files.emitted_outputs().is_empty());
    let candidates = files.collect_skipped_import_candidate_files(
        &super::SkippedImportProbe {
            tsconfig: catalog.config_for(&root.join("packages/plain/src/a.ts")),
            tsconfig_catalog: Some(&catalog),
            workspace: &workspace,
            import_resolution_cache: None,
            session: &session,
        },
        &facts,
    );
    assert!(
        candidates.is_empty(),
        "non-emitting sibling should not match: {candidates:?}"
    );
    let work = observer.snapshot().work;
    assert_eq!(
        work["graph.skipped_import_probes"],
        files.indexable().len() as u64
    );
    assert!(!work.contains_key("graph.skipped_tier_builds"));
}
