/// Build the shared diagnostic message for omitted build-output imports.
#[doc(hidden)]
pub fn build_output_imports_skipped_message(count: usize) -> String {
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
#[doc(hidden)]
pub struct OmittedBuildOutputProbe<'a> {
    #[doc(hidden)]
    pub tsconfig: &'a TsConfig,
    #[doc(hidden)]
    pub tsconfig_catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
    #[doc(hidden)]
    pub workspace: &'a crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    #[doc(hidden)]
    pub import_resolution_cache:
        Option<&'a crate::codebase::ts_resolver::ImportResolutionCache>,
    #[doc(hidden)]
    pub session: &'a crate::codebase::analysis_session::AnalysisSession,
}

impl GraphFiles {
    pub(crate) fn cached_omitted_build_output_count(
        &self,
        compute: impl FnOnce() -> usize,
    ) -> usize {
        *self.skipped.omitted_build_output_count.get_or_init(compute)
    }

    #[doc(hidden)]
    pub fn count_omitted_build_output_imports<'a>(
        &self,
        importers: impl IntoIterator<Item = &'a Path>,
        probe: &OmittedBuildOutputProbe<'_>,
        with_facts: impl Fn(&Path, &mut dyn FnMut(&TsFileFacts)) + Sync,
    ) -> usize {
        let mask = self.withheld_build_output_mask();
        if mask == 0 {
            return 0;
        }
        let root = self.skipped_root();
        let prefilter = SkippedPreFilter::new(
            root,
            mask,
            probe.tsconfig,
            probe.tsconfig_catalog,
            probe.session,
        );
        let ordinary_visible = self.ordinary();
        let ordinary_resolver = std::sync::OnceLock::new();
        let probe_sets = std::sync::OnceLock::new();
        let probe_lookup = std::sync::OnceLock::new();
        let probe_cache = crate::codebase::ts_resolver::ImportResolutionCache::default();
        let probe_resolver = std::sync::OnceLock::new();
        let mut seen_importers = crate::fx::fx_set();
        let unique: Vec<&'a Path> = importers
            .into_iter()
            .filter(|importer| seen_importers.insert(*importer))
            .collect();
        let count_one = |importer: &Path| -> usize {
            if crate::invocation::check_timeout().is_err() {
                return 0;
            }
            let in_skipped_dir = path_has_admittable_dir(root, importer, mask);
            let mut count = 0usize;
            let mut seen_specifiers = BTreeSet::new();
            let mut importer_rule: Option<Option<&SkippedConfigRule>> = None;
            with_facts(importer, &mut |facts| {
                let mut check = |specifier: &str, kind: ImportKind| {
                    if seen_specifiers.contains(specifier)
                        || !prefilter.specifier_may_target_skipped(
                            specifier,
                            importer,
                            in_skipped_dir,
                            Some(probe.workspace),
                            &mut importer_rule,
                        )
                    {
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
                    let found = ordinary.classify_import(
                        specifier,
                        importer,
                        probe.workspace,
                        ordinary_visible,
                        kind,
                    );
                    // A visible declaration can hide withheld JavaScript and a
                    // visible default can hide a withheld types condition.
                    let target = if found.typescript_workspace_checked() {
                        found.workspace_path()
                    } else {
                        found.preferred_path()
                    };
                    if target.is_some() {
                        return;
                    }
                    let (withheld, all) = probe_sets.get_or_init(|| {
                        let withheld = self.materialize_withheld_build_output_files();
                        let mut all = withheld.clone();
                        // Admission already classified these paths, even when no
                        // import resolved. Reuse the raw candidates without ordinary
                        // files or canonical aliases from the resolver projection.
                        if let Some(tiers) = self.initialized_tiers() {
                            all.extend(tiers.candidates.iter_visible().cloned());
                        } else if self.has_skipped_candidates() {
                            all.extend(self.materialize_skipped_candidates(probe.session));
                        }
                        (withheld, all)
                    });
                    let lookup = probe_lookup.get_or_init(|| WithheldPathLookup(all));
                    let resolver = probe_resolver.get_or_init(|| {
                        crate::codebase::ts_resolver::ProjectImportResolver::new(
                            probe.tsconfig,
                            probe.tsconfig_catalog,
                            lookup,
                            Some(&probe_cache),
                            probe.session,
                        )
                    });
                    let all = resolver.classify_import(specifier, importer, probe.workspace, lookup, kind);
                    if all.visible_load_path(kind, lookup)
                        .is_some_and(|path| withheld.contains(path))
                    {
                        seen_specifiers.insert(specifier.to_owned());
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
            count
        };
        if unique.len() >= 1024 {
            use rayon::iter::{IntoParallelRefIterator, ParallelIterator};
            unique.par_iter().map(|importer| count_one(importer)).sum()
        } else {
            unique.iter().map(|importer| count_one(importer)).sum()
        }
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

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "tests/skipped_build_output.rs"]
mod skipped_build_output_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "skipped_build_output_tests.rs"]
mod build_output_tests;
