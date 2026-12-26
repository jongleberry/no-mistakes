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
fn referenced_config_keeps_unbounded_parent_globs() {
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
    assert!(filter.has_unrestricted_active);
    assert!(filter.specifier_may_target_skipped("@grove/leaf", &importer, false, None, &mut None));
}
