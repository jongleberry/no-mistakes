/// Build the shared diagnostic message for omitted build-output imports.
pub(crate) fn build_output_imports_skipped_message(count: usize) -> String {
    let (noun, verb) = if count == 1 {
        ("import", "was")
    } else {
        ("imports", "were")
    };
    format!(
        "{count} {noun} into tracked build-output folders (build, coverage, dist, target) \
         {verb} not followed; set filesystem.followBuildOutput: true to follow them"
    )
}

/// Inputs for counting non-computed imports into withheld build-output folders
/// by listing withheld build-output paths and resolving specifiers against
/// them without reading or parsing those files.
pub(crate) struct OmittedBuildOutputProbe<'a> {
    pub(crate) tsconfig: &'a TsConfig,
    pub(crate) tsconfig_catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
    pub(crate) workspace: &'a crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    pub(crate) import_resolution_cache:
        Option<&'a crate::codebase::ts_resolver::ImportResolutionCache>,
    pub(crate) session: &'a crate::codebase::analysis_session::AnalysisSession,
}

impl GraphFiles {
    pub(crate) fn cached_omitted_build_output_count(
        &self,
        compute: impl FnOnce() -> usize,
    ) -> usize {
        *self.skipped.omitted_build_output_count.get_or_init(compute)
    }

    pub(crate) fn count_omitted_build_output_imports<'a>(
        &self,
        importers: impl IntoIterator<Item = &'a Path>,
        probe: &OmittedBuildOutputProbe<'_>,
        with_facts: impl Fn(&Path, &mut dyn FnMut(&TsFileFacts)),
    ) -> usize {
        let mask = self.withheld_build_output_mask();
        if mask == 0 {
            return 0;
        }
        let root = self.skipped_root();
        let prefilter = SkippedPreFilter::new(root, mask, probe.tsconfig, probe.tsconfig_catalog);
        let ordinary_visible = self.ordinary();
        let ordinary_resolver = std::sync::OnceLock::new();
        let withheld_files = std::sync::OnceLock::new();
        let get_withheld = || withheld_files.get_or_init(|| self.materialize_withheld_build_output_files());
        let mut count = 0usize;
        let mut seen_importers = BTreeSet::new();
        for importer in importers {
            if crate::invocation::check_timeout().is_err() {
                break;
            }
            if !seen_importers.insert(importer) {
                continue;
            }
            let in_skipped_dir = path_has_admittable_dir(root, importer, mask);
            let mut seen_specifiers = BTreeSet::new();
            with_facts(importer, &mut |facts| {
                let mut check = |specifier: &str, kind: ImportKind| {
                    if !prefilter.specifier_may_target_skipped(
                        specifier,
                        importer,
                        in_skipped_dir,
                        Some(probe.workspace),
                    ) {
                        return;
                    }
                    if !seen_specifiers.insert(specifier.to_owned()) {
                        return;
                    }
                    let ordinary = ordinary_resolver.get_or_init(|| {
                        crate::codebase::ts_resolver::ProjectImportResolver::new(
                            probe.tsconfig,
                            probe.tsconfig_catalog,
                            ordinary_visible,
                            probe.import_resolution_cache,
                            probe.session,
                        )
                    });
                    if ordinary
                        .classify_import(
                            specifier,
                            importer,
                            probe.workspace,
                            ordinary_visible,
                            kind,
                        )
                        .preferred_path()
                        .is_some()
                    {
                        return;
                    }
                    if specifier_targets_withheld_build_output(
                        ordinary,
                        probe.workspace,
                        specifier,
                        importer,
                        kind,
                        &get_withheld,
                    ) {
                        count += 1;
                    }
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
            });
        }
        count
    }
}

struct WithheldPathLookup<'a>(&'a crate::fx::PathSet);

impl crate::codebase::ts_resolver::VisiblePathLookup for WithheldPathLookup<'_> {
    fn contains_visible(&self, path: &Path) -> bool {
        self.0.contains(path)
    }
    fn visit_visible(&self, visit: &mut dyn FnMut(&Path)) {
        for path in self.0 {
            visit(path);
        }
    }
    fn visible_cache_key(&self) -> Vec<PathBuf> {
        let mut keys: Vec<PathBuf> = self.0.iter().cloned().collect();
        keys.sort();
        keys
    }
    fn normalized_visible(&self) -> std::sync::Arc<crate::fx::PathSet> {
        std::sync::Arc::new(self.0.clone())
    }
    fn visible_len(&self) -> usize {
        self.0.len()
    }
    fn visible_alias(&self, path: &Path) -> Option<PathBuf> {
        self.0.contains(path).then(|| path.to_path_buf())
    }
}

fn specifier_targets_withheld_build_output<'a>(
    ordinary: &crate::codebase::ts_resolver::ProjectImportResolver<'_>,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    specifier: &str,
    importer: &Path,
    kind: ImportKind,
    get_withheld: &impl Fn() -> &'a crate::fx::PathSet,
) -> bool {
    let withheld = get_withheld();
    let local = ordinary.resolution_candidates(specifier, importer);
    if !local.is_empty() && local.iter().any(|candidate| withheld.contains(candidate)) {
        return true;
    }
    if !specifier.starts_with('.')
        && !Path::new(specifier).is_absolute()
        && (specifier.starts_with('#')
            || (workspace.has_resolvable_packages()
                && workspace.recognizes_specifier_from(specifier, importer)))
    {
        return ordinary
            .workspace_target(
                workspace,
                specifier,
                importer,
                &WithheldPathLookup(withheld),
                kind.into(),
            )
            .is_some();
    }
    false
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "tests/skipped_build_output.rs"]
mod skipped_build_output_tests;
