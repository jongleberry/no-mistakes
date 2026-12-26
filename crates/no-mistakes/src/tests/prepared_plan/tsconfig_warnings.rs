use super::closure::PreparedGraph;
use super::{javascript_dependency_framework, PreparedTestPlanRequest, TestFramework};
use crate::tests::Warning;
use no_mistakes::codebase::dependencies::graph::NodeId;
use no_mistakes::codebase::ts_resolver::TsConfigDiagnostic;
use std::path::{Path, PathBuf};

impl PreparedTestPlanRequest {
    pub(in crate::tests) fn warn_unaccounted_tsconfigs(&self, plan: &mut crate::tests::TestPlan) {
        if !plan
            .unaccounted_changed_files
            .iter()
            .any(|file| file.ends_with(".json"))
        {
            return;
        }
        let catalog = &self.tsconfig_catalog;
        let paths = catalog.config_paths();
        for file in &plan.unaccounted_changed_files {
            let absolute = crate::config::resolve(&self.root, Path::new(file));
            if paths.iter().any(|(index, path)| {
                *path == absolute
                    || catalog
                        .resolver_scope_at(Some(*index))
                        .2
                        .contains(&absolute)
            }) {
                plan.warnings.push(Warning {
                    r#type: "typescript-config-unaccounted".into(),
                    file: file.clone(),
                    line: None,
                    message: format!("No test accounts for `{file}`. Compiler options can change emitted code and module resolution. Run the affected suite or enable fallback for unaccounted changes."),
                });
            }
        }
    }

    /// The tsconfig problems that can change which tests a `framework` plan
    /// selects. A JavaScript plan, or one for all frameworks, reads every
    /// importer, except those that link the same way under any config. Any
    /// other plan follows a TypeScript import only behind a file that its own
    /// tests reach.
    pub(crate) fn tsconfig_warnings(&self, framework: Option<TestFramework>) -> Vec<Warning> {
        let prepared = self.graph.get().and_then(|graph| graph.as_ref().ok());
        let diagnostics = match framework {
            Some(native) if !javascript_dependency_framework(framework) => prepared
                .map(|prepared| self.native_tsconfig_diagnostics(native, prepared))
                .unwrap_or_default(),
            _ => {
                let Some(prepared) = prepared else {
                    return self.warnings_for(self.tsconfig_catalog.diagnostics());
                };
                let independent = &prepared.config_independent;
                let files = prepared.graph_files.indexable().iter();
                let dependent = files.filter(|file| !independent.contains(*file));
                self.tsconfig_catalog
                    .record_held_configs(dependent.map(PathBuf::as_path));
                let mut diagnostics = self.tsconfig_catalog.diagnostics();
                self.tsconfig_catalog.drop_scanned_ambiguities(
                    &mut diagnostics,
                    independent.iter().map(PathBuf::as_path),
                );
                diagnostics
            }
        };
        let mut warnings = self.warnings_for(diagnostics);
        if let Some(prepared) = prepared.filter(|_| javascript_dependency_framework(framework)) {
            warnings.extend(super::super::impact::version_warnings(
                &self.root,
                &prepared.graph,
            ));
        }
        warnings
    }

    fn warnings_for(&self, diagnostics: Vec<TsConfigDiagnostic>) -> Vec<Warning> {
        diagnostics
            .into_iter()
            .map(|diagnostic| self.tsconfig_warning(diagnostic))
            .collect()
    }

    /// Another framework's plan can share this graph and catalog, so ask only
    /// for the files behind these tests. An alias lost in a configured route
    /// file can hide the route itself, so those files count without being
    /// reached. A Cargo plan follows crate targets, never an import.
    fn native_tsconfig_diagnostics(
        &self,
        framework: TestFramework,
        prepared: &PreparedGraph,
    ) -> Vec<TsConfigDiagnostic> {
        if framework == TestFramework::Cargo {
            return Vec::new();
        }
        let tests = self
            .discover_tests(framework)
            .map(|discovered| discovered.tests)
            .unwrap_or_default()
            .into_iter()
            .map(NodeId::file)
            .collect::<Vec<_>>();
        let reached = prepared.graph.deps_of(&tests, None, None);
        let indexable = prepared.graph_files.indexable();
        let mut files = reached
            .iter()
            .filter_map(|entry| entry.node.as_file())
            .filter(|file| no_mistakes::codebase::dependencies::extract::is_indexable(file))
            .collect::<Vec<&Path>>();
        if self.prepared_graph_config.has_project_routes() {
            files.extend(
                indexable
                    .iter()
                    .filter(|file| {
                        self.prepared_graph_config
                            .route_file_may_serve(&self.root, file)
                    })
                    .map(PathBuf::as_path),
            );
        }
        self.tsconfig_catalog.diagnostics_for(&files)
    }

    fn tsconfig_warning(&self, diagnostic: TsConfigDiagnostic) -> Warning {
        Warning {
            r#type: crate::tests::unresolved_config::warning_type(diagnostic.kind).into(),
            message: diagnostic.detail,
            file: diagnostic
                .file
                .or(diagnostic.config)
                .and_then(|path| {
                    path.strip_prefix(&self.root)
                        .ok()
                        .map(no_mistakes_invocation::RepoPath::slash_os_display)
                })
                .unwrap_or_default(),
            line: None,
        }
    }
}
