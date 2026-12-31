#[path = "tsconfig_warnings_native.rs"]
mod native;
pub use native::script_graph_warnings;

use super::{javascript_dependency_framework, PreparedTestPlanRequest, TestFramework};
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use no_mistakes_core::tests::diff_parser::DiffFileStatus;
use no_mistakes_core::tests::Warning;
use no_mistakes_core::codebase::ts_resolver::TsConfigDiagnostic;
use std::path::{Path, PathBuf};

impl PreparedTestPlanRequest {
    pub fn warn_unaccounted_tsconfigs(&self, plan: &mut no_mistakes_core::tests::TestPlan) {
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
            let absolute = no_mistakes_core::codebase::ts_resolver::normalize_path(
                &no_mistakes_core::config::resolve(&self.root, Path::new(file)),
            );
            let is_missing = deleted.contains(&absolute) || !absolute.exists();
            if configs.contains(&absolute)
                || (!is_missing && is_compiler_config_name(&absolute))
                || (file.ends_with(".json")
                    && is_missing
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

    /// The tsconfig and TypeScript/JavaScript parse-error problems that can
    /// change which tests a `framework` plan selects. A JavaScript plan, or
    /// one for all frameworks, reads every importer, except those that link
    /// the same way under any config. Any other plan filters tsconfig problems
    /// to files its tests reach and configured route files, and reports script
    /// parse errors whenever it can depend on TypeScript or JavaScript files.
    pub fn tsconfig_warnings(&self, framework: Option<TestFramework>) -> Vec<Warning> {
        let prepared = self.graph.get().and_then(|graph| graph.as_ref().ok());
        let diagnostics = match framework {
            Some(native) if !javascript_dependency_framework(framework) => {
                return prepared
                    .map(|prepared| self.native_warnings(native, prepared))
                    .unwrap_or_default();
            }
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
            warnings.extend(native::script_graph_warnings(&self.root, &prepared.graph));
        }
        warnings
    }

    pub(super) fn warnings_for(&self, diagnostics: Vec<TsConfigDiagnostic>) -> Vec<Warning> {
        diagnostics
            .into_iter()
            .map(|diagnostic| self.tsconfig_warning(diagnostic))
            .collect()
    }

    fn tsconfig_warning(&self, diagnostic: TsConfigDiagnostic) -> Warning {
        Warning {
            r#type: crate::unresolved_config::warning_type(diagnostic.kind).into(),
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

pub fn is_compiler_config_name(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            matches!(name, "tsconfig.json" | "jsconfig.json")
                || ((name.starts_with("tsconfig.") || name.starts_with("jsconfig."))
                    && name.ends_with(".json"))
        })
}

pub fn is_compiler_config_source(source: &str) -> bool {
    let Some(serde_json::Value::Object(map)) = no_mistakes_core::config::parse_jsonc_value(source)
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
