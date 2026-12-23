//! Opt-in Turbo (`turbo.json`) and Nx (`nx.json`, `project.json`) task input evaluator.

mod compile;
mod nx;
mod nx_cross;
mod nx_expand;
mod nx_fileset;
mod nx_graph;
mod nx_in_project;
mod nx_index;
mod nx_manifest;
mod nx_object;
mod nx_project_patterns;
mod nx_projects;
mod nx_referencing;
mod patterns;
mod syntax;
mod turbo;
mod turbo_expand;
mod turbo_list;
mod turbo_task;

use crate::codebase::ts_source::SourceStore;
use crate::tests::Warning;
use no_mistakes_rule_kernel::config::ci_checks::TaskInputRef;
use patterns::{normalize_rel_path, FileSet};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Arc, OnceLock};

pub(crate) const UNANALYZABLE_WARNING_TYPE: &str = "task-input-unanalyzable";

/// How to cover what Nx infers from imports. A check command can follow imports; a test-plan
/// trigger can only name paths.
const CHECK_IMPORT_REMEDY: &str =
    "add the project's source files to the check's `entrypoints`, which follows imports (pass \
     `--tsconfig` when the aliases are in `tsconfig.base.json`), or declare the dependencies in \
     `implicitDependencies` or `package.json`";
const TRIGGER_IMPORT_REMEDY: &str =
    "add the imported source files to the trigger's `paths`, or declare the dependencies in \
     `implicitDependencies` or `package.json`";

/// Compiled task-input matchers and any structured warnings emitted while loading them.
#[derive(Debug, Default)]
pub(crate) struct CompiledTaskInputs {
    groups: Vec<FileSet>,
    warnings: Vec<Warning>,
}

impl CompiledTaskInputs {
    pub(crate) fn matches(&self, rel_path: &str) -> bool {
        let normalized = normalize_rel_path(rel_path);
        self.groups.iter().any(|set| set.matches(&normalized))
    }

    pub(crate) fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Root-relative view of task configs shared through [`SourceStore`].
pub(crate) struct TaskInputView<'a> {
    root: &'a Path,
    sources: &'a SourceStore,
    files: OnceLock<Vec<String>>,
    nx_projects: OnceLock<nx_index::NxProjects>,
    import_remedy: &'static str,
}

impl<'a> TaskInputView<'a> {
    pub(crate) fn new(root: &'a Path, sources: &'a SourceStore) -> Self {
        Self {
            root,
            sources,
            files: OnceLock::new(),
            nx_projects: OnceLock::new(),
            import_remedy: CHECK_IMPORT_REMEDY,
        }
    }

    /// A view whose warnings give a test-plan trigger's way to cover imports.
    pub(crate) fn for_triggers(mut self) -> Self {
        self.import_remedy = TRIGGER_IMPORT_REMEDY;
        self
    }

    pub(crate) fn compile(&self, refs: &[TaskInputRef]) -> CompiledTaskInputs {
        let mut out = CompiledTaskInputs::default();
        for entry in refs {
            let mut warnings = Vec::new();
            if let Some(spec) = &entry.turbo {
                out.groups
                    .extend(turbo::compile_turbo(self, spec, &mut warnings));
            }
            if let Some(spec) = &entry.nx {
                out.groups.extend(nx::compile_nx(self, spec, &mut warnings));
            }
            // Each project an input is read in repeats what it warns about.
            let mut seen = BTreeSet::new();
            warnings.retain(|warning| seen.insert((warning.file.clone(), warning.message.clone())));
            out.warnings.extend(warnings);
        }
        out
    }

    pub(super) fn load_json_object(&self, rel_path: &str) -> Result<Arc<Value>, Warning> {
        let normalized = normalize_rel_path(rel_path);
        let abs_path = crate::config::resolve(self.root, Path::new(&normalized));
        self.sources
            .task_config(&abs_path, &normalized)
            .map_err(|message| unanalyzable_warning(&normalized, message))
    }

    /// A `package.json`, from the cache workspace discovery parses it into.
    fn manifest(&self, rel_path: &str) -> Result<Arc<Value>, String> {
        let abs_path = crate::config::resolve(self.root, Path::new(rel_path));
        self.sources
            .parse_json_path(&abs_path)
            .map_err(|_| format!("`{rel_path}` cannot be read as JSON"))
    }

    fn visible_files(&self) -> &[String] {
        self.files.get_or_init(|| {
            let root = crate::codebase::ts_resolver::normalize_path(self.root);
            let paths = self.sources.inventory().paths();
            paths
                .iter()
                .map(|path| crate::codebase::ts_source::relative_slash_path(&root, path))
                .collect()
        })
    }

    /// The package manager's workspace globs; `None` when they cannot be read.
    fn workspace_globs(&self) -> Option<Vec<String>> {
        crate::codebase::workspaces::load_workspace_globs_from_source_store(self.root, self.sources)
            .ok()
    }

    /// Discovered once, on the first input that reaches another project.
    fn nx_projects(&self) -> &nx_index::NxProjects {
        self.nx_projects
            .get_or_init(|| nx_index::NxProjects::new(nx_projects::discover(self)))
    }
}

pub(super) fn unanalyzable_warning(file: &str, message: impl Into<String>) -> Warning {
    Warning {
        r#type: UNANALYZABLE_WARNING_TYPE.to_string(),
        message: message.into(),
        file: normalize_rel_path(file),
        line: None,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
