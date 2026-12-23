//! Opt-in Turbo (`turbo.json`) and Nx (`nx.json`, `project.json`) task input evaluator.

mod compile;
mod nx;
mod nx_expand;
mod nx_fileset;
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
use std::path::Path;
use std::sync::Arc;

pub(crate) const UNANALYZABLE_WARNING_TYPE: &str = "task-input-unanalyzable";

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
}

impl<'a> TaskInputView<'a> {
    pub(crate) fn new(root: &'a Path, sources: &'a SourceStore) -> Self {
        Self { root, sources }
    }

    pub(crate) fn compile(&self, refs: &[TaskInputRef]) -> CompiledTaskInputs {
        let mut out = CompiledTaskInputs::default();
        for entry in refs {
            if let Some(spec) = &entry.turbo {
                out.groups
                    .extend(turbo::compile_turbo(self, spec, &mut out.warnings));
            }
            if let Some(spec) = &entry.nx {
                out.groups
                    .extend(nx::compile_nx(self, spec, &mut out.warnings));
            }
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
