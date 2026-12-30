use anyhow::Result;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, NodeId};
use no_mistakes_core::codebase::rules::config_diagnostic::ConfigAnchor;
use no_mistakes_core::codebase::rules::required_entrypoint_reachability::runtime_edge_kinds;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

mod paths;

pub use no_mistakes_core::codebase::rules::required_entrypoint_reachability::RULE_ID;

#[derive(Debug, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) source_globs: Vec<String>,
    pub(crate) entrypoints: Vec<String>,
    pub(crate) max_depth: Option<usize>,
}

pub use paths::validate_rule;

pub fn check_with_graph_and_inferred(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    graph: &DepGraph,
    inferred_roots: Option<&no_mistakes_core::codebase::config::InferredRoots>,
    sources: Option<&no_mistakes_core::codebase::ts_source::SourceStore>,
) -> Result<Vec<RuleFinding>> {
    let file_universe = files
        .iter()
        .map(|path| no_mistakes_core::codebase::ts_resolver::normalize_path(path))
        .collect::<no_mistakes_core::fx::PathSet>();
    let mut findings = Vec::new();
    for rule in config.rule_applications(RULE_ID) {
        let options: Options = rule.try_rule_options()?;
        let mut inferred_roots = inferred_roots.cloned().unwrap_or_default();
        let source_filter =
            no_mistakes_core::codebase::rules::path_filter::RulePathFilter::new_with_inferred(
                root,
                config,
                rule,
                &mut inferred_roots,
            );
        let source_filter = source_filter?;
        let scoped_files = files
            .iter()
            .filter(|path| source_filter.is_match(path))
            .cloned()
            .collect::<Vec<_>>();
        let target_roots = no_mistakes_core::codebase::rules::target_roots_with_inferred(
            root,
            config,
            rule,
            &mut inferred_roots,
        );
        let anchor = ConfigAnchor::resolve(root, config, sources, rule);
        findings.extend(check_rule_application(
            root,
            &options,
            &scoped_files,
            &target_roots,
            graph,
            &file_universe,
            &anchor,
        )?);
    }
    no_mistakes_core::codebase::rules::sort_findings(&mut findings);
    Ok(findings)
}

fn check_rule_application(
    root: &Path,
    options: &Options,
    scoped_files: &[PathBuf],
    target_roots: &[PathBuf],
    graph: &DepGraph,
    file_universe: &no_mistakes_core::fx::PathSet,
    anchor: &ConfigAnchor,
) -> Result<Vec<RuleFinding>> {
    let mut findings = Vec::new();
    if options.source_globs.is_empty() {
        findings.push(config_finding(
            anchor,
            anchor.option_line("sourceGlobs"),
            "each rule entry requires at least one sourceGlobs pattern",
            None,
        ));
    }
    if options.entrypoints.is_empty() {
        findings.push(config_finding(
            anchor,
            anchor.option_line("entrypoints"),
            "each rule entry requires at least one entrypoint",
            None,
        ));
    }

    let mut source_files = HashSet::new();
    for (index, pattern) in options.source_globs.iter().enumerate() {
        match no_mistakes_core::codebase::rules::matching_files(
            root,
            std::slice::from_ref(pattern),
            scoped_files,
            target_roots,
        ) {
            Ok(matches) if matches.is_empty() => findings.push(config_finding(
                anchor,
                anchor.option_item_line("sourceGlobs", index),
                &format!("sourceGlobs pattern `{pattern}` matched no files"),
                Some(pattern.clone()),
            )),
            Ok(matches) => source_files.extend(matches),
            Err(error) => findings.push(config_finding(
                anchor,
                anchor.option_item_line("sourceGlobs", index),
                &format!("invalid sourceGlobs pattern `{pattern}`: {error}"),
                Some(pattern.clone()),
            )),
        }
    }

    let mut entrypoint_paths = Vec::new();
    let mut entrypoint_labels = Vec::new();
    for (index, configured) in options.entrypoints.iter().enumerate() {
        let path = paths::resolve_entrypoint(root, configured);
        if path
            .as_ref()
            .is_none_or(|path| !file_universe.contains(path) || !graph.contains_file(path))
        {
            findings.push(config_finding(
                anchor,
                anchor.option_item_line("entrypoints", index),
                &format!("entrypoint `{configured}` does not exist"),
                Some(configured.clone()),
            ));
            continue;
        }
        let path = path.expect("validated entrypoint path");
        entrypoint_labels.push(relative_slash_path(root, &path));
        entrypoint_paths.push(path);
    }
    entrypoint_labels.sort();
    entrypoint_labels.dedup();
    entrypoint_paths.sort();
    entrypoint_paths.dedup();

    if !entrypoint_paths.is_empty() {
        let allowed = runtime_edge_kinds();
        let roots = entrypoint_paths
            .iter()
            .cloned()
            .map(NodeId::file)
            .collect::<Vec<_>>();
        let mut reachable = graph
            .deps_of_in_file_universe(&roots, options.max_depth, Some(&allowed), file_universe)
            .into_iter()
            .filter_map(|entry| entry.node.as_file().map(Path::to_path_buf))
            .collect::<HashSet<_>>();
        reachable.extend(entrypoint_paths);
        paths::require_sources(graph, reachable.iter().chain(source_files.iter()))?;
        let target = entrypoint_labels.join(",");
        for source in source_files {
            let source = no_mistakes_core::codebase::ts_resolver::normalize_path(&source);
            if reachable.contains(&source) {
                continue;
            }
            let file = relative_slash_path(root, &source);
            findings.push(RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: file.clone(),
                line: 1,
                message: format!(
                    "{file} is not runtime-reachable from configured entrypoints: {target}"
                ),
                import: None,
                target: Some(target.clone()),
            });
        }
    }
    Ok(findings)
}

fn config_finding(
    anchor: &ConfigAnchor,
    line: usize,
    message: &str,
    target: Option<String>,
) -> RuleFinding {
    anchor.emit(RULE_ID, line, format!("{RULE_ID}: {message}"), None, target)
}

#[cfg(test)]
mod tests;
