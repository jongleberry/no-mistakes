//! Opt-in Turbo (`turbo.json`) and Nx (`nx.json`, `project.json`) task input evaluator.

mod nx;
mod nx_expand;
mod patterns;
mod turbo;

use crate::codebase::ts_source::SourceStore;
use crate::tests::Warning;
use no_mistakes_rule_kernel::config::ci_checks::TaskInputRef;
use patterns::{matches_ordered, normalize_rel_path, OrderedPattern};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(crate) const UNANALYZABLE_WARNING_TYPE: &str = "task-input-unanalyzable";

/// Compiled task-input matchers and any structured warnings emitted while loading them.
#[derive(Debug, Default)]
pub(crate) struct CompiledTaskInputs {
    groups: Vec<Vec<OrderedPattern>>,
    warnings: Vec<Warning>,
}

impl CompiledTaskInputs {
    pub(crate) fn matches(&self, rel_path: &str) -> bool {
        let normalized = normalize_rel_path(rel_path);
        self.groups
            .iter()
            .any(|patterns| matches_ordered(patterns, &normalized))
    }

    pub(crate) fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Invocation-scoped cache of parsed Turbo/Nx JSONC config files backed by [`SourceStore`].
pub(crate) struct TaskInputCache<'a> {
    root: &'a Path,
    sources: &'a SourceStore,
    parsed: BTreeMap<PathBuf, Result<Value, String>>,
}

impl<'a> TaskInputCache<'a> {
    pub(crate) fn new(root: &'a Path, sources: &'a SourceStore) -> Self {
        Self {
            root,
            sources,
            parsed: BTreeMap::new(),
        }
    }

    pub(crate) fn compile(&mut self, refs: &[TaskInputRef]) -> CompiledTaskInputs {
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

    pub(super) fn load_json_object(&mut self, rel_path: &str) -> Result<Value, Warning> {
        let normalized = normalize_rel_path(rel_path);
        let abs_path = crate::config::resolve(self.root, Path::new(&normalized));
        let entry = self.parsed.entry(abs_path.clone()).or_insert_with(|| {
            let source = self
                .sources
                .read_source_path(&abs_path)
                .map_err(|err| format!("failed to read `{normalized}`: {err}"))?;
            let parsed = jsonc_parser::parse_to_serde_value(&source, &Default::default())
                .map_err(|err| format!("failed to parse JSONC `{normalized}`: {err}"))?;
            match parsed {
                Some(Value::Object(map)) => Ok(Value::Object(map)),
                Some(_) => Err(format!("expected JSON object at root of `{normalized}`")),
                None => Err(format!("empty JSON document in `{normalized}`")),
            }
        });
        match entry {
            Ok(value) => Ok(value.clone()),
            Err(message) => Err(unanalyzable_warning(&normalized, message.clone())),
        }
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
