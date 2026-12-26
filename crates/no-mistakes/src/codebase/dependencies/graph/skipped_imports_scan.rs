fn file_has_candidate_specifier(
    facts: &TsFileFacts,
    path: &Path,
    in_skipped_dir: bool,
    prefilter: &SkippedPreFilter<'_>,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
) -> bool {
    let mut found = false;
    for extracted in module_references(facts) {
        for_each_import_operation(extracted, |imp| {
            if !found
                && !imp.computed
                && prefilter.specifier_may_target_skipped(
                    &imp.specifier,
                    path,
                    in_skipped_dir,
                    Some(workspace),
                )
            {
                found = true;
            }
        });
        if found {
            return true;
        }
    }
    vitest_import_calls(facts).into_iter().any(|call| {
        !call.computed
            && prefilter.specifier_may_target_skipped(
                call.specifier,
                path,
                in_skipped_dir,
                Some(workspace),
            )
    })
}

/// The targets of one file's imports that only a skipped folder holds.
fn skipped_targets(
    path: &Path,
    facts: &TsFileFacts,
    graph_files: &GraphFiles,
    resolver: &GraphImportResolver<'_>,
    prefilter: &SkippedPreFilter<'_>,
    probe: &SkippedImportProbe<'_>,
    jest: &[Vec<CompiledModuleNameMapping>],
) -> Vec<PathBuf> {
    let in_skipped_dir = path_has_admittable_dir(prefilter.root, path, prefilter.dir_mask);
    let mut targets = Vec::new();
    let mut check = |specifier: &str, kind: ImportKind| {
        targets.extend(jest.iter().filter_map(|mapper| {
            graph_files
                .jest_mapped_target(mapper, specifier, probe.session)
                .filter(|target| !graph_files.contains_visible(target))
        }));
        if !prefilter.specifier_may_target_skipped(
            specifier,
            path,
            in_skipped_dir,
            Some(probe.workspace),
        ) {
            return;
        }
        let found = resolver.classify_import(specifier, path, probe.workspace, graph_files, kind);
        targets.extend(
            [found.resolver_path(), found.workspace_path()]
                .into_iter()
                .flatten()
                .filter_map(|target| graph_files.reachable_visible_path(target))
                .filter(|target| !graph_files.ordinary().contains_visible(target))
                .map(Path::to_path_buf),
        );
    };
    for extracted in module_references(facts) {
        for_each_import_operation(extracted, |imp| {
            if !imp.computed {
                check(&imp.specifier, imp.kind);
            }
        });
    }
    for call in vitest_import_calls(facts) {
        if !call.computed {
            check(call.specifier, ImportKind::Dynamic);
        }
    }
    targets
}
