/// Fast negative filter deciding whether an unresolved specifier can possibly
/// resolve to a file in one of the repository's admittable skipped folders or
/// to an emitted output path.
/// A wrong `true` costs one resolution; a wrong `false` loses an edge.
pub(crate) struct SkippedPreFilter<'a> {
    pub(crate) root: &'a Path,
    pub(crate) dir_mask: u8,
    emitted: EmittedPrefilterIndex,
    catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
    session: &'a crate::codebase::analysis_session::AnalysisSession,
    fallback_rule: SkippedConfigRule,
    config_rules: Vec<SkippedConfigRule>,
    active_dir_set: crate::fx::PathSet,
    has_unrestricted_active: bool,
    any_config_active: bool,
}

impl<'a> SkippedPreFilter<'a> {
    pub(crate) fn new(
        root: &'a Path,
        dir_mask: u8,
        tsconfig: &TsConfig,
        catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
        session: &'a crate::codebase::analysis_session::AnalysisSession,
    ) -> Self {
        Self::new_with_emitted(root, dir_mask, &[], tsconfig, catalog, session)
    }

    pub(crate) fn new_with_emitted(
        root: &'a Path, dir_mask: u8, emitted_outputs: &[PathBuf], tsconfig: &TsConfig,
        catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
        session: &'a crate::codebase::analysis_session::AnalysisSession,
    ) -> Self {
        let emitted = EmittedPrefilterIndex::from_outputs(root, emitted_outputs);
        let mut active_dir_set = crate::fx::PathSet::default();
        let mut has_unrestricted_active = false;
        let (fallback_rule, config_rules, any_config_active) = match catalog {
            Some(catalog) => {
                let rules = catalog.map_config_scopes(|cfg, dir, real_dir| {
                    let rule = skipped_config_rule_with_emitted(root, dir_mask, &emitted, cfg);
                    if rule.is_active() {
                        active_dir_set.insert(dir.to_path_buf());
                        if real_dir != dir { active_dir_set.insert(real_dir.to_path_buf()); }
                    }
                    rule
                });
                let active = rules.iter().any(SkippedConfigRule::is_active);
                if active {
                    match catalog.additional_scope_roots(|i| rules[i].is_active()) {
                        Some(paths) if paths.iter().all(|path| path.starts_with(root)) => active_dir_set.extend(paths),
                        _ => has_unrestricted_active = true,
                    }
                }
                (SkippedConfigRule::default(), if active { rules } else { Vec::new() }, active)
            }
            None => {
                let rule = skipped_config_rule_with_emitted(root, dir_mask, &emitted, tsconfig);
                let active = rule.is_active();
                (rule, Vec::new(), active)
            }
        };
        Self { root, dir_mask, emitted, catalog, session, fallback_rule, config_rules, active_dir_set, has_unrestricted_active, any_config_active }
    }

    fn rule_for_scope(&self, scope: Option<usize>) -> Option<&SkippedConfigRule> {
        match self.catalog {
            Some(_) => scope.and_then(|index| self.config_rules.get(index)),
            None => Some(&self.fallback_rule),
        }
    }

    fn resolve_rule(&self, importing_file: &Path) -> Option<&SkippedConfigRule> {
        let Some(catalog) = self.catalog else { return Some(&self.fallback_rule); };
        // Only prune within the same project tree as the include bases.
        let possible = |path: &Path| !path.starts_with(self.root) || has_ancestor_in(path, &self.active_dir_set);
        if !self.has_unrestricted_active && !possible(importing_file)
            && !self.session.canonical_alias_for(importing_file).is_some_and(|alias| possible(&alias))
        {
            return None;
        }
        self.rule_for_scope(catalog.silent_resolver_scope_index_for(importing_file))
    }

    fn check_common(
        &self,
        specifier: &str,
        importing_file: &Path,
        in_skipped_dir: bool,
        workspace: Option<&crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
    ) -> Option<bool> {
        if self.dir_mask == 0 && self.emitted.is_empty() { return Some(false); }
        if specifier.starts_with('#') { return Some(true); }
        if specifier.starts_with('.') || Path::new(specifier).is_absolute() {
            return Some(in_skipped_dir || specifier_has_admittable_dir(specifier, self.dir_mask)
                || self.emitted.matches_relative_or_absolute(specifier, importing_file));
        }
        if specifier_has_admittable_dir(specifier, self.dir_mask) { return Some(true); }
        if workspace.is_some_and(|w| { w.has_resolvable_packages() && w.recognizes_specifier_from(specifier, importing_file) }) {
            return Some(true);
        }
        (!self.any_config_active).then_some(false)
    }

    /// Cheap import-text check scoped to the importing file's own `TsConfig`.
    /// `importer_rule` memoizes the owning config lookup across one file's imports.
    pub(crate) fn specifier_may_target_skipped<'b>(
        &'b self,
        specifier: &str,
        importing_file: &Path,
        in_skipped_dir: bool,
        workspace: Option<&crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
        importer_rule: &mut Option<Option<&'b SkippedConfigRule>>,
    ) -> bool {
        if let Some(known) = self.check_common(specifier, importing_file, in_skipped_dir, workspace) {
            return known;
        }
        let rule = *importer_rule.get_or_insert_with(|| self.resolve_rule(importing_file));
        rule.is_some_and(|rule| rule.matches_bare_specifier(specifier, &self.emitted))
    }

    pub(crate) fn may_target_skipped(
        &self,
        specifier: &str,
        importing_file: &Path,
        in_skipped_dir: bool,
        ordinary: &crate::codebase::ts_resolver::ProjectImportResolver<'_>,
        workspace: Option<&crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
    ) -> bool {
        if let Some(known) = self.check_common(specifier, importing_file, in_skipped_dir, workspace) {
            return known;
        }
        let rule = match ordinary.cached_scope_index_for(importing_file) {
            Some(scope) => self.rule_for_scope(scope),
            None => self.resolve_rule(importing_file),
        };
        rule.is_some_and(|rule| rule.matches_bare_specifier(specifier, &self.emitted))
    }
}

struct SkippedResolver<'a> {
    tsconfig: &'a TsConfig,
    catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
    graph_files: &'a GraphFiles,
    ordinary_visible: &'a dyn crate::codebase::ts_resolver::VisiblePathLookup,
    session: &'a crate::codebase::analysis_session::AnalysisSession,
    prefilter: SkippedPreFilter<'a>,
    resolver: std::sync::OnceLock<crate::codebase::ts_resolver::ProjectImportResolver<'a>>,
}

impl<'a> SkippedResolver<'a> {
    fn new(
        tsconfig: &'a TsConfig,
        catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
        graph_files: &'a GraphFiles,
        ordinary_visible: &'a dyn crate::codebase::ts_resolver::VisiblePathLookup,
        session: &'a crate::codebase::analysis_session::AnalysisSession,
    ) -> Self {
        let prefilter = SkippedPreFilter::new_with_emitted(
            graph_files.skipped_root(), graph_files.candidate_dir_mask(), graph_files.emitted_outputs(), tsconfig, catalog, session,
        );
        Self { tsconfig, catalog, graph_files, ordinary_visible, session, prefilter, resolver: std::sync::OnceLock::new() }
    }

    fn resolver(&self) -> (
        &crate::codebase::ts_resolver::ProjectImportResolver<'a>,
        &dyn crate::codebase::ts_resolver::VisiblePathLookup,
    ) {
        let tiers = self.graph_files.get_or_init_tiers(self.session);
        let reachable = tiers.reachable_visible(self.session);
        let resolver = self.resolver.get_or_init(|| {
            crate::codebase::ts_resolver::ProjectImportResolver::new_with_prepared_visible(
                self.tsconfig, self.catalog, std::sync::Arc::clone(reachable), Some(&tiers.cache), self.session,
            )
        });
        (resolver, reachable.as_ref())
    }

    fn second_for(
        &self,
        specifier: &str,
        importing_file: &Path,
        ordinary: &crate::codebase::ts_resolver::ProjectImportResolver<'_>,
        workspace: Option<&crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
    ) -> Option<(
        &crate::codebase::ts_resolver::ProjectImportResolver<'a>,
        &dyn crate::codebase::ts_resolver::VisiblePathLookup,
    )> {
        let in_skipped_dir = path_has_admittable_dir(self.prefilter.root, importing_file, self.prefilter.dir_mask);
        self.prefilter
            .may_target_skipped(specifier, importing_file, in_skipped_dir, ordinary, workspace)
            .then(|| self.resolver())
    }
}

include!("skipped_prefilter_emitted.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "skipped_prefilter_tests.rs"]
mod perf_tests;
