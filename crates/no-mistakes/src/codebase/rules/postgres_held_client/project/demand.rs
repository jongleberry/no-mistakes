//! Both Postgres rules share one projection, even when the dispatcher is
//! currently executing only one application. Keep the union of their roots.
use super::{DepGraph, FileId, FxHashMap, Path, PathBuf};
use crate::codebase::dependencies::graph::KnownCallTargetRef;
use crate::codebase::rules::{
    path_filter::RulePathFilter, postgres_explain_write_rollback as explain,
};
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::NoMistakesConfig;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

pub(super) fn call_files(
    root: &Path,
    config: &NoMistakesConfig,
    paths: &[PathBuf],
    ids: &FxHashMap<PathBuf, FileId>,
    graph: &DepGraph,
) -> Option<Vec<bool>> {
    let mut needed = vec![false; paths.len()];
    // A malformed row must still be diagnosed by its own rule. Fall back to
    // the complete projection when we cannot determine its scope here.
    for rule in config.rules.iter().filter(|row| row.enabled) {
        let embedded = match rule.rule.as_str() {
            super::super::RULE_ID => None,
            explain::RULE_ID => {
                let options = rule.try_rule_options::<explain::Options>().ok()?;
                Some(explain::validate_options(&options).ok()?)
            }
            _ => continue,
        };
        let filter = RulePathFilter::new(root, config, rule).ok()?;
        for (path, selected) in paths.iter().zip(&mut needed) {
            if !*selected
                && filter.is_match(path)
                && embedded.as_ref().is_none_or(|options| {
                    options.matches_embedded_path(&relative_slash_path(root, path))
                })
            {
                *selected = true;
            }
        }
    }

    if needed.iter().all(|&selected| selected) {
        return None;
    }
    // Follow the same aggregate imports as project_file, including type
    // imports and re-exports. Resolved calls can cross file boundaries
    // independently of a local import (e.g. a forwarded callback).
    let mut pending: Vec<_> = (0..paths.len()).filter(|&i| needed[i]).collect();
    while let Some(index) = pending.pop() {
        let file = &paths[index];
        let mut follow = |path: &Path| {
            if let Some(&FileId(id)) = ids.get(path) {
                let i = id as usize;
                if !needed[i] {
                    needed[i] = true;
                    pending.push(i);
                }
            }
        };
        for target in graph.aggregate_import_files(file) {
            follow(target);
        }
        for site in graph.call_sites_in_file(file) {
            for candidate in site.targets() {
                match candidate.target {
                    KnownCallTargetRef::RepositoryFunction { file, .. }
                    | KnownCallTargetRef::ModuleExport {
                        repository_target: Some((file, _)),
                        ..
                    } => follow(file),
                    _ => {}
                }
            }
        }
    }
    Some(needed)
}
