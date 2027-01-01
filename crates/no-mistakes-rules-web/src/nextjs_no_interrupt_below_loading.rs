use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::config::InferredRoots;
use no_mistakes_core::codebase::dependencies::graph::{
    DepGraph, EdgeKind, KnownCallTargetRef, ResolvedCallSite,
};
use no_mistakes_core::codebase::rules::call_policy::site_source_node;
use no_mistakes_core::codebase::rules::path_filter::RulePathFilter;
use no_mistakes_core::codebase::rules::{sort_findings, target_roots_with_inferred};
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

mod prerequisites;
mod routes;

pub use no_mistakes_core::codebase::rules::nextjs_no_interrupt_below_loading::RULE_ID;

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Options {
    interrupt_helpers: Vec<String>,
}

pub fn validate_options(rule: &RuleDef) -> Result<()> {
    rule.strict_rule_options::<Options>().map(drop)
}

fn interrupts(site: &ResolvedCallSite, options: &Options) -> bool {
    options
        .interrupt_helpers
        .iter()
        .any(|h| h == site.source_callee.as_ref())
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

pub fn check(
    root: &Path,
    config: &NoMistakesConfig,
    shared: &CheckFactMap,
    graph: &DepGraph,
    sources: Option<&SourceStore>,
    inferred: Option<&InferredRoots>,
    session: Option<&AnalysisSession>,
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
        let filter = RulePathFilter::new_with_inferred(root, config, rule, &mut inferred)?;
        let apps: Vec<_> = target_roots_with_inferred(root, config, rule, &mut inferred)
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
    sort_findings(&mut findings);
    suppressed.sort();
    suppressed.dedup();
    Ok(AnalysisDiagnostics {
        findings,
        advisories: Vec::new(),
        suppressed,
    })
}
