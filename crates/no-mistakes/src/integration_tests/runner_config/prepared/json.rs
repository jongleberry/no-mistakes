use super::{
    project_config, BTreeMap, CheckInputFailure, ConfigProjectInput, Framework, Path,
    PreparedIntegrationRunnerConfigs, ProjectResult, RunnerConfigFileFacts,
};
use crate::integration_tests::runner_config::with_unresolved_vitest_projects;

impl PreparedIntegrationRunnerConfigs {
    pub(super) fn scoped_resolver(&self) -> crate::codebase::ts_resolver::ScopedImportResolver<'_> {
        let resolver = crate::codebase::ts_resolver::ScopedImportResolver::from_visible(
            &self.tsconfig_catalog,
            &self.visible_files,
        )
        .with_shared_cache(self.visible_files.resolver_cache());
        match self.sources.as_ref() {
            Some(sources) => resolver.with_sources(std::sync::Arc::clone(sources)
                as std::sync::Arc<dyn no_mistakes_ts_analysis::source_access::SourceAccess>),
            None => resolver,
        }
    }

    pub(super) fn parse_json(&self, path: &Path, source: &str) -> RunnerConfigFileFacts {
        let path = crate::codebase::ts_resolver::normalize_path(path);
        let specs = self
            .specs
            .iter()
            .filter(|spec| spec.path == path)
            .collect::<Vec<_>>();
        debug_assert!(!specs.is_empty(), "JSON config path must be prepared");
        let config_dir = path.parent().unwrap_or(&self.root);
        let resolver = self.scoped_resolver();
        let (results, unresolved_vitest) = with_unresolved_vitest_projects(|| {
            specs
            .into_iter()
            .map(|spec| ProjectResult {
                framework: spec.framework,
                raw: spec.raw.clone(),
                deadline_error: None,
                projects: if spec.framework == Framework::Jest {
                    project_config::load_jest_json_projects(
                        &ConfigProjectInput {
                            root: &self.root,
                            framework: spec.framework,
                            raw: &spec.raw,
                            path: &path,
                            source,
                            config_dir,
                            resolver: &resolver,
                        },
                        &self.visible_files,
                    )
                    .map_err(CheckInputFailure::from_error)
                } else if spec.framework == Framework::Vitest
                    && crate::integration_tests::is_vitest_project_array_path(&path)
                {
                    let mapped = project_config::mapped_directory(
                        &self.root,
                        spec.framework,
                        &path,
                        &self.vitest_directories,
                    );
                    project_config::load_vitest_json_projects(ConfigProjectInput {
                        root: &self.root,
                        framework: spec.framework,
                        raw: &spec.raw,
                        path: &path,
                        source,
                        config_dir: mapped.as_deref().unwrap_or(config_dir),
                        resolver: &resolver,
                    }, mapped.as_deref())
                    .map_err(CheckInputFailure::from_error)
                } else {
                    Err(CheckInputFailure::source(path.clone(), format!(
                        "unsupported {} JSON config filename: {}; use vitest.workspace.json or vitest.projects.json",
                        spec.framework.as_str(),
                        path.display()
                    )))
                },
            })
            .collect()
        });
        RunnerConfigFileFacts {
            unavailable: false,
            results,
            analyses: BTreeMap::new(),
            vitest_patterns: Default::default(),
            has_config_export: true,
            unresolved_vitest,
        }
    }
}
