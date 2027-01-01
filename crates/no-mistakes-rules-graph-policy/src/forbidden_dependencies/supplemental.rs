use super::first_import::FirstImport;
use super::helpers::edge_kind_str;
use super::selectors::Selectors;
use super::RULE_ID;
use globset::GlobSet;
use no_mistakes_core::codebase::dependencies::graph::{
    DepGraph, NodeEntry, SupplementalImportKind,
};
use no_mistakes_core::codebase::dependencies::{EdgeKind, ModuleGlobMatcher};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::HashSet;
use std::path::Path;

pub(super) struct OriginSupplementalContext<'a> {
    pub root: &'a Path,
    pub resolved_path: &'a Path,
    pub root_str: &'a str,
    pub file: &'a str,
    pub allowed: Option<&'a HashSet<EdgeKind>>,
    pub module_matcher: Option<&'a ModuleGlobMatcher>,
    pub file_matcher: Option<&'a GlobSet>,
    pub selectors: &'a Selectors<'a>,
}

pub(super) fn collect_supplemental_findings(
    graph: &DepGraph,
    entries: &[NodeEntry],
    ctx: &OriginSupplementalContext<'_>,
    first_import: &mut FirstImport<'_>,
    findings: &mut Vec<RuleFinding>,
) {
    let mut node_modules: Vec<Target<'_>> = Vec::new();
    let mut unresolved_files: Vec<Target<'_>> = Vec::new();

    for importer in std::iter::once(ctx.resolved_path)
        .chain(entries.iter().filter_map(|entry| entry.node.as_file()))
    {
        for (kind, specifier, edges) in graph.supplemental_import_targets(importer, ctx.allowed) {
            match kind {
                SupplementalImportKind::ExternalNodeModule => {
                    merge_target_edges(
                        &mut node_modules,
                        specifier.to_string(),
                        (importer, specifier),
                        &edges,
                    );
                }
                SupplementalImportKind::UnresolvedRelative => {
                    let target_path = unresolved_relative_repo_path(ctx.root, importer, specifier);
                    merge_target_edges(
                        &mut unresolved_files,
                        target_path,
                        (importer, specifier),
                        &edges,
                    );
                }
            }
        }
    }

    for (specifier, via_edges, (importer, name)) in node_modules {
        let Some(matched_via) = ctx
            .module_matcher
            .and_then(|matcher| matcher.matched_via(&specifier, &via_edges))
        else {
            continue;
        };
        let from = first_import.describe_specifier(ctx.resolved_path, importer, name);
        findings.push(build_finding(
            ctx,
            ("module", from),
            specifier,
            &matched_via,
        ));
    }

    for (target_rel, via_edges, (importer, name)) in unresolved_files {
        let matched = ctx.file_matcher.is_some_and(|matcher| {
            matcher.is_match(&target_rel)
                && !ctx
                    .selectors
                    .allows_relative(ctx.resolved_path, &target_rel)
        });
        if !matched {
            continue;
        }
        let from = first_import.describe_specifier(ctx.resolved_path, importer, name);
        findings.push(build_finding(ctx, ("file", from), target_rel, &via_edges));
    }
}

/// A target, its edges, and the first importer with the specifier it wrote.
type Target<'a> = (String, Vec<EdgeKind>, (&'a Path, &'a str));

fn merge_target_edges<'a>(
    targets: &mut Vec<Target<'a>>,
    name: String,
    first: (&'a Path, &'a str),
    edges: &[EdgeKind],
) {
    if let Some((_, existing, _)) = targets
        .iter_mut()
        .find(|(candidate, ..)| *candidate == name)
    {
        for edge in edges {
            if !existing.contains(edge) {
                existing.push(*edge);
            }
        }
    } else {
        targets.push((name, edges.to_vec(), first));
    }
}

fn build_finding(
    ctx: &OriginSupplementalContext<'_>,
    (kind, from): (&str, String),
    target_name: String,
    matched_via: &[EdgeKind],
) -> RuleFinding {
    let via: Vec<String> = matched_via.iter().map(edge_kind_str).collect();
    let via_joined = via.join(",");
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: ctx.file.to_string(),
        line: 1,
        message: format!(
            "{} reaches forbidden {kind} '{target_name}' via {via_joined}{from}.",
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
