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
/// without materializing, resolving, or reading any build-output file.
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
        let skip_dirs = self.skipped_skip_directories();
        let matcher = (!skip_dirs.is_empty())
            .then(|| crate::codebase::ts_source::SkipDirMatcher::from_slice(skip_dirs));
        let ordinary_visible = self.ordinary();
        let ordinary_resolver = std::sync::OnceLock::new();
        let mut seen_importers = BTreeSet::new();
        let unique: Vec<&'a Path> = importers
            .into_iter()
            .filter(|importer| seen_importers.insert(*importer))
            .collect();
        let count_one = |importer: &Path| -> usize {
            if crate::invocation::check_timeout().is_err() {
                return 0;
            }
            let mut count = 0usize;
            let mut seen_specifiers = BTreeSet::new();
            let mut importer_rule: Option<Option<&SkippedConfigRule>> = None;
            with_facts(importer, &mut |facts| {
                let mut check = |specifier: &str, kind: ImportKind| {
                    if !prefilter.specifier_may_target_skipped(
                        specifier,
                        importer,
                        false,
                        Some(probe.workspace),
                        &mut importer_rule,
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
                        root,
                        mask,
                        matcher.as_ref(),
                        ordinary,
                        probe.workspace,
                        specifier,
                        importer,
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

fn specifier_targets_withheld_build_output(
    root: &Path,
    mask: u8,
    matcher: Option<&crate::codebase::ts_source::SkipDirMatcher>,
    ordinary: &crate::codebase::ts_resolver::ProjectImportResolver<'_>,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    specifier: &str,
    importer: &Path,
) -> bool {
    let matches_candidate = |candidate: &Path| {
        let candidate = crate::codebase::ts_resolver::normalize_path(candidate);
        let Ok(relative) = candidate.strip_prefix(root) else {
            return false;
        };
        if relative.components().any(|component| {
            component
                .as_os_str()
                .to_str()
                .is_some_and(|name| crate::codebase::ts_source::NEVER_ADMITTED_DIRS.contains(&name))
        }) {
            return false;
        }
        if matcher.is_some_and(|matcher| matcher.matches(root, &candidate, false)) {
            return false;
        }
        path_has_admittable_dir(root, &candidate, mask)
    };
    if specifier.starts_with('.') {
        let base = importer.parent().unwrap_or(root);
        return matches_candidate(&base.join(specifier));
    }
    if Path::new(specifier).is_absolute() {
        return matches_candidate(Path::new(specifier));
    }
    let conditions = ordinary.custom_conditions(importer);
    ordinary
        .mapped_paths(specifier, importer)
        .into_iter()
        .chain(workspace.named_paths(specifier, importer, conditions))
        .any(|candidate| matches_candidate(&candidate))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "skipped_build_output_tests.rs"]
mod build_output_tests;
