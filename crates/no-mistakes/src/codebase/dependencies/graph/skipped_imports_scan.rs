impl GraphFiles {
    fn candidate_files(
        &self,
        probe: &SkippedImportProbe<'_>,
        facts: &dyn TsFactLookup,
        jest: &[BoundMapper],
        withheld_mask: u8,
    ) -> Vec<PathBuf> {
        if self.is_skipped_tiered_or_probed() || !self.has_skipped_candidates() {
            return Vec::new();
        }
        let prefilter = SkippedPreFilter::new_with_emitted(
            self.skipped_root(),
            self.candidate_dir_mask() | withheld_mask,
            self.emitted_outputs(),
            probe.tsconfig,
            probe.tsconfig_catalog,
            probe.session,
        );
        probe
            .session
            .record_work("graph.skipped_import_probes", self.indexable.len() as u64);
        let matches = |path: &PathBuf| {
            let Some(file) = facts.get_ts_facts(path) else {
                // A lazy importer may acquire facts before diagnostics run.
                return withheld_mask != 0;
            };
            let in_skipped_dir = path_has_admittable_dir(prefilter.root, path, prefilter.dir_mask);
            file_has_candidate_specifier(
                file,
                path,
                in_skipped_dir,
                &prefilter,
                probe.workspace,
                jest,
            )
        };
        if self.indexable.len() >= 1024 {
            self.indexable
                .par_iter()
                .filter(|path| matches(path))
                .cloned()
                .collect()
        } else {
            self.indexable
                .iter()
                .filter(|path| matches(path))
                .cloned()
                .collect()
        }
    }

    /// Jest tries replacements in order, including eligible skipped files, and
    /// keeps the first match. Vitest returns every target its conditions allow.
    #[doc(hidden)]
    pub fn runner_targets(
        &self,
        source: &Path,
        mapper: &BoundMapper,
        specifier: &str,
        load: ImportKind,
        session: &crate::codebase::analysis_session::AnalysisSession,
    ) -> Vec<PathBuf> {
        mapper.project_targets(source, specifier, load, |path| {
            // Package ownership and load conditions have already selected the
            // candidate. Only its visibility is shared across importers.
            let candidates = self.skipped.runner_candidates.get_or_init(Default::default);
            let key = path.as_os_str();
            let cell = match candidates.get(key) {
                Some(entry) => entry.clone(),
                None => candidates.entry(key.to_owned()).or_default().clone(),
            };
            // Drop the map guard before canonicalizing or initializing tiers.
            *cell.get_or_init(|| {
                session.record_work("graph.runner_candidate_lookups", 1);
                self.visible_path(path).is_some()
                    || (path_has_admittable_dir(self.skipped_root(), path, self.candidate_dir_mask())
                        && self.get_or_init_tiers(session).contains_reachable(path))
            })
        })
    }
}

fn file_has_candidate_specifier(
    facts: &TsFileFacts,
    path: &Path,
    in_skipped_dir: bool,
    prefilter: &SkippedPreFilter<'_>,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    jest: &[BoundMapper],
) -> bool {
    let mut found = false;
    let mut importer_rule: Option<Option<&SkippedConfigRule>> = None;
    // A Jest alias can map into a skipped folder without naming it.
    let mut candidate = |specifier: &str| {
        prefilter.specifier_may_target_skipped(
            specifier,
            path,
            in_skipped_dir,
            Some(workspace),
            &mut importer_rule,
        ) || jest
            .iter()
            .any(|mapper| mapper.matches_specifier(specifier))
    };
    for extracted in module_references(facts).chain(&facts.jsdoc.imports) {
        for_each_import_operation(extracted, |imp| {
            if !found && !imp.computed && candidate(&imp.specifier) {
                found = true;
            }
        });
        if found {
            return true;
        }
    }
    vitest_import_calls(facts)
        .into_iter()
        .any(|call| !call.computed && candidate(call.specifier))
}

/// The targets of one file's imports that only a skipped folder or emitted
/// output holds (including unbuilt/virtual outputs outside skipped folders).
fn skipped_targets(
    path: &Path,
    facts: &TsFileFacts,
    graph_files: &GraphFiles,
    resolver: &GraphImportResolver<'_>,
    prefilter: &SkippedPreFilter<'_>,
    probe: &SkippedImportProbe<'_>,
    jest: &[BoundMapper],
) -> Vec<PathBuf> {
    let in_skipped_dir = path_has_admittable_dir(prefilter.root, path, prefilter.dir_mask);
    let mut targets = Vec::new();
    let mut importer_rule: Option<Option<&SkippedConfigRule>> = None;
    let mut check = |specifier: &str, kind: ImportKind| {
        if !jest.is_empty() {
            let load = crate::codebase::ts_resolver::workspace_import_kind(
                resolver,
                probe.workspace,
                path,
                kind,
            );
            targets.extend(jest.iter().flat_map(|mapper| {
                graph_files
                    .runner_targets(path, mapper, specifier, load, probe.session).into_iter()
                    .filter(|target| !graph_files.contains_visible(target))
            }));
        }
        if !prefilter.specifier_may_target_skipped(
            specifier,
            path,
            in_skipped_dir,
            Some(probe.workspace),
            &mut importer_rule,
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
    for extracted in module_references(facts).chain(&facts.jsdoc.imports) {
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
