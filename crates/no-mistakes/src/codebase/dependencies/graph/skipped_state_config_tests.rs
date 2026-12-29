use super::perf_tests::{prepare_reverse_files, repository};
use std::path::Path;
use std::sync::Arc;

#[test]
fn apply_filesystem_config_fast_path_tracks_outside_fixtures_accurately() {
    let root = Path::new("/srv/demo");
    let fixtures_bit = super::admittable_dir_bit("fixtures");
    let dist_bit = super::admittable_dir_bit("dist");

    let nested_only = Arc::new(vec![root.join("dist/fixtures/item.ts")]);
    let mut files = super::GraphFiles::from_files(vec![root.join("src/app.ts")]);
    files.set_deferred_skipped_candidates(root, nested_only, Vec::new(), true);
    assert_eq!(files.candidate_dir_mask(), dist_bit | fixtures_bit);
    files.apply_filesystem_config(&[], false);
    assert_eq!(files.candidate_dir_mask(), 0);
    assert_eq!(files.withheld_build_output_mask(), dist_bit);

    let mixed = Arc::new(vec![
        root.join("dist/a.ts"),
        root.join("src/fixtures/item.ts"),
    ]);
    let mut files = super::GraphFiles::from_files(vec![root.join("src/app.ts")]);
    files.set_deferred_skipped_candidates(root, mixed, Vec::new(), true);
    assert_eq!(files.candidate_dir_mask(), dist_bit | fixtures_bit);
    files.apply_filesystem_config(&[], false);
    assert_eq!(files.candidate_dir_mask(), fixtures_bit);
    assert_eq!(files.withheld_build_output_mask(), dist_bit);
}

#[test]
fn referenced_config_limits_skipped_probes_to_possible_owners() {
    let (_copy, root) = repository("skipped-reference-bounds");
    let (files, catalog, workspace, _, facts, _, session) = prepare_reverse_files(&root);
    let config = catalog.config_for(&root.join("elsewhere/reader.ts"));
    let filter = super::SkippedPreFilter::new(
        &root,
        files.candidate_dir_mask(),
        config,
        Some(&catalog),
        &session,
    );
    assert!(!filter.has_unrestricted_active);
    assert!(!super::has_ancestor_in(
        &root.join("elsewhere/reader.ts"),
        &filter.active_dir_set,
    ));
    let mut candidates = files.collect_skipped_import_candidate_files(
        &super::SkippedImportProbe {
            tsconfig: config,
            tsconfig_catalog: Some(&catalog),
            workspace: &workspace,
            import_resolution_cache: None,
            session: &session,
        },
        &facts,
    );
    candidates.sort();
    assert_eq!(
        candidates,
        [root.join("explicit/reader.ts"), root.join("tools/local/reader.ts")]
    );
}

#[test]
fn referenced_config_bounds_parent_globs_to_the_selected_subtree() {
    let (_copy, root) = repository("skipped-reference-wide");
    let (files, catalog, _, _, _, _, session) = prepare_reverse_files(&root);
    let importer = root.join("src/reader.ts");
    let config = catalog.config_for(&importer);
    let filter = super::SkippedPreFilter::new(
        &root,
        files.candidate_dir_mask(),
        config,
        Some(&catalog),
        &session,
    );
    assert!(!filter.has_unrestricted_active);
    assert!(!filter.specifier_may_target_skipped("@grove/leaf", &importer, false, None, &mut None));
    let importer = root.join("tools/reader.ts");
    assert!(filter.specifier_may_target_skipped("@grove/leaf", &importer, false, None, &mut None));
}
