use super::helpers::{edge_kind_str, repro_command};
use super::selectors::Selectors;
use super::{Options, RULE_ID};
use crate::codebase::dependencies::graph::{DepGraph, NodeEntry, NodeId, SupplementalImportKind};
use crate::codebase::dependencies::{EdgeKind, ModuleGlobMatcher};
use globset::GlobSet;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::HashSet;
use std::path::Path;

pub(super) struct OriginSupplementalContext<'a> {
    pub root: &'a Path,
    pub resolved_path: &'a Path,
    pub root_str: &'a str,
    pub file: &'a str,
    pub opts: &'a Options,
    pub allowed: Option<&'a HashSet<EdgeKind>>,
    pub module_matcher: Option<&'a ModuleGlobMatcher>,
    pub file_matcher: Option<&'a GlobSet>,
    pub selectors: &'a Selectors<'a>,
}

pub(super) fn collect_supplemental_findings(
    graph: &DepGraph,
    entries: &[NodeEntry],
    ctx: &OriginSupplementalContext<'_>,
    findings: &mut Vec<RuleFinding>,
) {
    let mut node_modules: Vec<(String, Vec<EdgeKind>)> = Vec::new();
    let mut unresolved_files: Vec<(String, Vec<EdgeKind>)> = Vec::new();

    for importer in std::iter::once(ctx.resolved_path)
        .chain(entries.iter().filter_map(|entry| entry.node.as_file()))
    {
        for (kind, specifier, edges) in graph.supplemental_import_targets(importer, ctx.allowed) {
            match kind {
                SupplementalImportKind::ExternalNodeModule => {
                    merge_target_edges(&mut node_modules, specifier.to_string(), &edges);
                }
                SupplementalImportKind::UnresolvedRelative => {
                    let target_path =
                        unresolved_relative_repo_path(ctx.root, importer, specifier);
                    merge_target_edges(&mut unresolved_files, target_path, &edges);
                }
            }
        }
    }

    for (specifier, via_edges) in node_modules {
        let Some(matched_via) = ctx
            .module_matcher
            .and_then(|matcher| matcher.matched_via(&specifier, &via_edges))
        else {
            continue;
        };
        let node = NodeId::module(specifier.clone());
        findings.push(build_finding(ctx, "module", specifier, &node, &matched_via));
    }

    for (target_rel, via_edges) in unresolved_files {
        let matched = ctx.file_matcher.is_some_and(|matcher| {
            matcher.is_match(&target_rel)
                && !ctx.selectors.allows_relative(ctx.resolved_path, &target_rel)
        });
        if !matched {
            continue;
        }
        let node = NodeId::file(ctx.root.join(&target_rel));
        findings.push(build_finding(ctx, "file", target_rel, &node, &via_edges));
    }
}

fn merge_target_edges(
    targets: &mut Vec<(String, Vec<EdgeKind>)>,
    name: String,
    edges: &[EdgeKind],
) {
    if let Some((_, existing)) = targets.iter_mut().find(|(candidate, _)| *candidate == name) {
        for edge in edges {
            if !existing.contains(edge) {
                existing.push(*edge);
            }
        }
    } else {
        targets.push((name, edges.to_vec()));
    }
}

fn build_finding(
    ctx: &OriginSupplementalContext<'_>,
    kind: &str,
    target_name: String,
    node: &NodeId,
    matched_via: &[EdgeKind],
) -> RuleFinding {
    let via: Vec<String> = matched_via.iter().map(edge_kind_str).collect();
    let via_joined = via.join(",");
    let repro = repro_command(ctx.file, &target_name, node, &ctx.opts.relationships);
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: ctx.file.to_string(),
        line: 1,
        message: format!(
            "{} reaches forbidden {kind} '{target_name}' via {via_joined}. Reproduce: {repro}",
            ctx.root_str,
        ),
        import: Some(via_joined),
        target: Some(target_name),
    }
}

pub(super) fn unresolved_relative_repo_path(
    root: &Path,
    importer: &Path,
    specifier: &str,
) -> String {
    let path_part = specifier.split(['?', '#']).next().unwrap_or(specifier);
    let importer_rel = no_mistakes_invocation::RepoPath::slash_portable_display(
        importer.strip_prefix(root).unwrap_or(importer),
    );
    let mut segments: Vec<&str> = match importer_rel.rsplit_once('/') {
        Some((dir, _)) => dir.split('/').filter(|seg| !seg.is_empty()).collect(),
        None => Vec::new(),
    };
    for seg in path_part.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if segments.last().is_some_and(|last| *last != "..") {
                    segments.pop();
                } else {
                    segments.push("..");
                }
            }
            other => segments.push(other),
        }
    }
    if segments.is_empty() {
        ".".to_string()
    } else {
        segments.join("/")
    }
}

#[cfg(test)]
#[path = "supplemental_tests.rs"]
mod tests;
