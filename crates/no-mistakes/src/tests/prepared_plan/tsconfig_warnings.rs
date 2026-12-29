use super::closure::PreparedGraph;
use super::{javascript_dependency_framework, PreparedTestPlanRequest, TestFramework};
use crate::fx::{FxHashMap, FxHashSet};
use crate::tests::diff_parser::DiffFileStatus;
use crate::tests::Warning;
use no_mistakes::codebase::dependencies::graph::NodeId;
use no_mistakes::codebase::ts_resolver::TsConfigDiagnostic;
use std::path::{Path, PathBuf};

impl PreparedTestPlanRequest {
    pub(in crate::tests) fn warn_unaccounted_tsconfigs(&self, plan: &mut crate::tests::TestPlan) {
        if plan.unaccounted_changed_files.is_empty() {
            return;
        }
        let catalog = &self.tsconfig_catalog;
        let paths = catalog.config_paths();
        let mut configs = FxHashSet::default();
        for (index, path) in &paths {
            configs.insert(path);
            configs.extend(catalog.resolver_scope_at(Some(*index)).2);
        }
        let deleted = self.collected.deleted.iter().collect::<FxHashSet<_>>();
        let mut hunks = FxHashMap::default();
        for diff in &self.collected.diff_files {
            if diff.status == DiffFileStatus::Deleted && !diff.removed_lines.is_empty() {
                hunks
                    .entry(&diff.path)
                    .or_insert(diff.removed_lines.as_slice());
            }
        }
        for file in &plan.unaccounted_changed_files {
            let absolute = no_mistakes::codebase::ts_resolver::normalize_path(
                &crate::config::resolve(&self.root, Path::new(file)),
            );
            if configs.contains(&absolute)
                || (file.ends_with(".json")
                    && (deleted.contains(&absolute) || !absolute.exists())
                    && self.is_deleted_compiler_config(&absolute, hunks.get(&absolute).copied()))
            {
                plan.warnings.push(Warning {
                    r#type: "typescript-config-unaccounted".into(),
                    file: file.clone(),
                    line: None,
                    message: format!("No test accounts for `{file}`. Compiler options can change emitted code and module resolution. Run the affected suite or enable fallback for unaccounted changes."),
                });
            }
        }
    }

    fn is_deleted_compiler_config(&self, absolute: &Path, removed: Option<&[String]>) -> bool {
        if let Some(lines) = removed {
            return is_compiler_config_name(absolute)
                || is_compiler_config_source(&lines.join("\n"));
        }
        match self.revisions.read_base_state(absolute) {
            super::revisions::RevisionRead::Present(source) => {
                is_compiler_config_name(absolute) || is_compiler_config_source(&source)
            }
            super::revisions::RevisionRead::Absent => false,
            super::revisions::RevisionRead::MissingRef | super::revisions::RevisionRead::Failed => {
                is_compiler_config_name(absolute)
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
            warnings.extend(super::super::impact::script_graph_warnings(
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

pub(in crate::tests) fn is_compiler_config_name(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            matches!(name, "tsconfig.json" | "jsconfig.json")
                || ((name.starts_with("tsconfig.") || name.starts_with("jsconfig."))
                    && name.ends_with(".json"))
        })
}

pub(in crate::tests) fn is_compiler_config_source(source: &str) -> bool {
    let Ok(Some(serde_json::Value::Object(map))) =
        jsonc_parser::parse_to_serde_value(source, &crate::config::jsonc_parse_options())
    else {
        return false;
    };
    ["compilerOptions", "typeAcquisition", "watchOptions"]
        .iter()
        .any(|key| map.get(*key).is_some_and(serde_json::Value::is_object))
        || map
            .get("references")
            .and_then(serde_json::Value::as_array)
            .is_some_and(|refs| {
                !refs.is_empty()
                    && refs
                        .iter()
                        .all(|item| item.get("path").is_some_and(serde_json::Value::is_string))
            })
}
