use super::call_policy::site_source_node;
use crate::codebase::dependencies::graph::{
    DepGraph, EdgeKind, GraphBuildPlan, KnownCallTargetRef, ResolvedCallSite,
};
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::NoMistakesConfig;
use crate::fx::{FxHashMap, FxHashSet};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

mod prerequisites;
mod routes;

pub const RULE_ID: &str = "nextjs-no-interrupt-below-loading";

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    interrupt_helpers: Vec<String>,
}

pub(crate) fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    config.rule_configured(RULE_ID).then(|| GraphBuildPlan {
        calls: true,
        jsx_renders: true,
        ..Default::default()
    })
}

fn interrupts(site: &ResolvedCallSite, options: &Options) -> bool {
    options.interrupt_helpers.contains(&site.source_callee)
        || site.targets().any(|candidate| {
            matches!(
                candidate.target,
                KnownCallTargetRef::ModuleExport {
                    specifier: "next/navigation",
                    export_path: "redirect"
                        | "permanentRedirect"
                        | "notFound"
                        | "forbidden"
                        | "unauthorized",
                    ..
                }
            )
        })
}

pub(crate) fn check(
    root: &Path,
    config: &NoMistakesConfig,
    shared: &crate::codebase::check_facts::CheckFactMap,
    graph: &DepGraph,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    inferred: Option<&crate::codebase::config::InferredRoots>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
) -> Result<AnalysisDiagnostics> {
    let files = shared.graph_file_universe();
    let mut loading: FxHashMap<&Path, &Path> = FxHashMap::default();
    for file in files
        .iter()
        .filter(|file| routes::route_stem(file) == Some("loading"))
    {
        if let Some(dir) = file.parent() {
            loading
                .entry(dir)
                .and_modify(|existing| *existing = (*existing).min(file.as_path()))
                .or_insert(file.as_path());
        }
    }
    let mut findings = Vec::new();
    let mut suppressed = Vec::new();
    let mut inferred = inferred.cloned().unwrap_or_default();
    for rule in config.rule_applications(RULE_ID) {
        let options: Options = rule.strict_rule_options()?;
        let filter = super::path_filter::RulePathFilter::new_with_inferred(
            root,
            config,
            rule,
            &mut inferred,
        )?;
        let apps: Vec<_> = super::target_roots_with_inferred(root, config, rule, &mut inferred)
            .into_iter()
            .flat_map(|dir| {
                [
                    dir.join("app"),
                    no_mistakes_invocation::RepoPath::resolve_os_path(&dir, "src/app"),
                ]
            })
            .collect();
        // Propagate once through callable identities. Merely importing a helper
        // from the same module as a redirect must not taint a route.
        let seeds: Vec<_> = graph
            .resolved_call_sites()
            .iter()
            .filter(|site| interrupts(site, &options))
            .map(site_source_node)
            .collect();
        let callers = graph.dependents_of(
            &seeds,
            None,
            Some(&HashSet::from([EdgeKind::Call, EdgeKind::ReactRender])),
        );
        let affected: FxHashSet<_> = seeds
            .into_iter()
            .chain(callers.into_iter().map(|entry| entry.node))
            .collect();
        let mut selected = Vec::new();
        for file in files {
            let Some(loading_file) = routes::boundary(file, &apps, &loading) else {
                continue;
            };
            if !filter.is_match(file) {
                continue;
            }
            selected.push(file.clone());
            let boundary = relative_slash_path(root, loading_file);
            // Only the default export renders here. Other exports (for
            // example server actions) may interrupt on a separate request.
            let entries = graph
                .resolve_exported_callable_root(file, "default")
                .unwrap_or_default();
            if entries.is_empty() {
                let before = suppressed.len();
                prerequisites::check_factory(
                    root,
                    graph,
                    shared,
                    file,
                    sources,
                    session,
                    &mut suppressed,
                )?;
                for item in &mut suppressed[before..] {
                    item.reason = rule.with_message(std::mem::take(&mut item.reason));
                }
            }
            let message = rule.with_message(
                "Navigation can interrupt after streaming starts, leaving status 200. Move the check above the loading boundary or move the boundary below it.".to_owned(),
            );
            let mut report = |line, name: &str| {
                findings.push(RuleFinding {
                    rule: RULE_ID.into(),
                    file: relative_slash_path(root, file),
                    line,
                    message: format!("{message} ({name} below {boundary})"),
                    import: Some(name.to_owned()),
                    target: Some(boundary.clone()),
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                });
            };
            for entry in entries {
                // JSX rendering and re-exporting a component have no call site
                // in the route. Anchor the finding on the route module.
                if entry.as_file() != Some(file.as_path()) && affected.contains(&entry) {
                    report(1, "re-exported default component");
                    continue;
                }
                if graph
                    .dependencies_of_node(&entry)
                    .into_iter()
                    .flatten()
                    .any(|(target, kind)| {
                        *kind == EdgeKind::ReactRender && affected.contains(target)
                    })
                {
                    report(1, "rendered component");
                }
                for site in graph.call_sites_in_file(file) {
                    if site_source_node(site) == entry
                        && (interrupts(site, &options)
                            || site.targets().any(|target| {
                                target.node.is_some_and(|node| affected.contains(node))
                            }))
                    {
                        report(site.line as usize, &site.source_callee);
                    }
                }
            }
        }
        prerequisites::register(graph, shared, &selected, session)?;
    }
    super::sort_findings(&mut findings);
    suppressed.sort();
    suppressed.dedup();
    Ok(AnalysisDiagnostics {
        findings,
        advisories: Vec::new(),
        suppressed,
    })
}
