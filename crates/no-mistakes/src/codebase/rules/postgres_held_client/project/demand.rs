//! Both Postgres rules share one projection, even when the dispatcher is
//! currently executing only one application. Keep the union of their roots.
use super::{
    project_file, CheckFactMap, DepGraph, FileId, FileProjection, FxHashMap, Path, PathBuf,
    ProjectedGraph,
};
use crate::codebase::dependencies::graph::KnownCallTargetRef;
use crate::codebase::rules::{
    path_filter::RulePathFilter, postgres_explain_write_rollback as explain,
};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use no_mistakes_postgres_rules::held_client::model::ProjectProjection;
use rayon::prelude::*;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

pub(in crate::codebase::rules) fn project_graph(
    root: &Path,
    config: &NoMistakesConfig,
    sources: &SourceStore,
    graph: &DepGraph,
    facts: &CheckFactMap,
) -> ProjectedGraph {
    let mut paths: Vec<PathBuf> = facts
        .graph_file_universe()
        .iter()
        .map(|path| normalize_path(path))
        .collect();
    paths.sort();
    paths.dedup();
    let path_to_id: FxHashMap<PathBuf, FileId> = paths
        .iter()
        .enumerate()
        .map(|(idx, path)| (path.clone(), FileId(idx as u32)))
        .collect();
    let calls = call_files(root, config, sources, &paths, &path_to_id, graph);
    let files: Vec<FileProjection> = paths
        .par_iter()
        .enumerate()
        .map(|(i, path)| {
            let needed = calls.as_ref().is_none_or(|files| files[i]);
            project_file(root, path, graph, facts, &path_to_id, needed)
        })
        .collect();
    ProjectedGraph {
        project: ProjectProjection { files },
        path_to_id,
    }
}

fn call_files(
    root: &Path,
    config: &NoMistakesConfig,
    sources: &SourceStore,
    paths: &[PathBuf],
    ids: &FxHashMap<PathBuf, FileId>,
    graph: &DepGraph,
) -> Option<Vec<bool>> {
    let mut needed = vec![false; paths.len()];
    // A malformed row must still be diagnosed by its own rule. Fall back to
    // the complete projection when we cannot determine its scope here.
    let applications = config.rules.iter().filter(|row| {
        row.enabled && matches!(row.rule.as_str(), super::super::RULE_ID | explain::RULE_ID)
    });
    let projects = applications
        .clone()
        .flat_map(|row| &row.projects)
        .filter_map(|name| config.projects.get(name));
    // An incomplete inventory cannot safely narrow an inferred project.
    if !sources.inventory_is_complete() && projects.clone().any(|project| project.root.is_none()) {
        return None;
    }
    let mut inferred = sources.inferred_roots_for_projects(root, projects);
    for rule in applications {
        let embedded = if rule.rule == explain::RULE_ID {
            let options = rule.try_rule_options::<explain::Options>().ok()?;
            Some(explain::validate_options(&options).ok()?)
        } else {
            None
        };
        let filter = RulePathFilter::new_with_inferred(root, config, rule, &mut inferred).ok()?;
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
