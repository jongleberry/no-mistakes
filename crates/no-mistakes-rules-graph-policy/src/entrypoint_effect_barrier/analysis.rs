use super::config::Selection;
use super::options::Options;
use super::trace::{ranks_before, trace_root, SinkHit, SinkMap, SinkPath};
use super::RULE_ID;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::{CallRoot, DepGraph};
use no_mistakes_core::codebase::rules::allow_audit::AllowAudit;
use no_mistakes_core::codebase::rules::call_site_allow;
use no_mistakes_core::codebase::rules::query_reached_per_item::config::Sinks;
use no_mistakes_core::codebase::rules::query_reached_per_item::traces::{node_label, source_node};
use no_mistakes_core::codebase::rules::RuleFinding;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::config::v2::NoMistakesConfig;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[expect(
    clippy::too_many_arguments,
    reason = "analysis borrows the prepared graph, facts, selection, and audit as independent request-scoped inputs"
)]
pub(super) fn analyze(
    root: &Path,
    application: &no_mistakes_core::config::v2::schema::RuleDef,
    options: &Options,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    facts: &CheckFactMap,
    selection: &Selection,
    audit: &AllowAudit,
    session: Option<&no_mistakes_core::codebase::analysis_session::AnalysisSession>,
) -> Result<Vec<RuleFinding>> {
    super::prerequisites::require_reachable(graph, selection.entrypoint_files.iter(), session)?;
    let matchers = options
        .effects
        .iter()
        .map(|kind| (kind.as_str(), Sinks::new(&config.effects[kind], graph)))
        .collect::<Vec<_>>();
    let mut sinks: SinkMap<'_> = BTreeMap::new();
    for site in graph.resolved_call_sites() {
        for (kind, matcher) in &matchers {
            if matcher.match_site(site).is_some() {
                sinks
                    .entry(source_node(site))
                    .or_default()
                    .push(SinkHit { site, kind });
            }
        }
    }
    if sinks.is_empty() && graph.parse_errors().next().is_none() {
        return Ok(Vec::new());
    }
    let call_roots = selection
        .entrypoint_files
        .iter()
        .flat_map(|file| {
            std::iter::once(CallRoot::Module(file.clone())).chain(
                facts
                    .ts
                    .get(file)
                    .into_iter()
                    .flat_map(|file_facts| file_facts.ts.exported_functions.iter().cloned())
                    .map(|symbol| CallRoot::Function {
                        file: file.clone(),
                        symbol,
                    }),
            )
        })
        .collect::<Vec<_>>();
    let roots = graph.expand_call_roots(&call_roots);
    if roots.is_empty() {
        return Ok(Vec::new());
    }
    let excluded_edges = super::callbacks::barrier_callback_edges(graph, facts, selection);
    let sink_nodes = sinks.keys().collect::<no_mistakes_core::fx::FxHashSet<_>>();
    let excluded_nodes = selection
        .barrier_nodes
        .iter()
        .collect::<no_mistakes_core::fx::FxHashSet<_>>();
    let traces = roots
        .par_iter()
        .map(|root| {
            trace_root(
                graph,
                root,
                &sinks,
                &sink_nodes,
                &excluded_nodes,
                &excluded_edges,
            )
        })
        .collect::<Vec<_>>();
    if graph.parse_errors().next().is_some() {
        let reached = traces
            .iter()
            .flat_map(|trace| &trace.reached)
            .collect::<no_mistakes_core::fx::FxHashSet<_>>();
        // A malformed import can prevent the target node from being built.
        let failed = graph
            .failed_call_sites()
            .filter(|site| reached.contains(&source_node(site)))
            .flat_map(|site| graph.failed_call_sources(site))
            .map(PathBuf::as_path);
        let files = reached
            .iter()
            .filter_map(|node| node.as_file())
            .chain(failed);
        super::prerequisites::require_reachable(graph, files, session)?;
    }
    let mut best: BTreeMap<(PathBuf, u32, String), SinkPath<'_>> = BTreeMap::new();
    for trace in traces {
        for path in trace.paths {
            let key = (
                path.hit.site.file.clone(),
                path.hit.site.offset,
                path.hit.kind.to_string(),
            );
            if best
                .get(&key)
                .is_none_or(|current| ranks_before(&path, current, root))
            {
                best.insert(key, path);
            }
        }
    }
    let base_message = application.with_message(
        "request handler reaches a configured effect without passing through a configured barrier; route through the barrier or add a justified allowance".to_owned(),
    );
    let mut findings = Vec::new();
    for ((_, _, kind), path) in best {
        let site = path.hit.site;
        let file = relative_slash_path(root, &site.file);
        if audit.usage.suppress(
            options
                .allow
                .iter()
                .map(|entry| call_site_allow::matches(entry, &file, site, site.line)),
        ) {
            continue;
        }
        let mut labels = path.nodes.iter().map(node_label).collect::<Vec<_>>();
        labels.push(site.source_callee.clone());
        let call_path = labels.join(" → ");
        let handler = path.root.display_name(root);
        findings.push(RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_string(),
            file,
            line: site.line as usize,
            message: format!(
                "{base_message}: handler `{handler}` reaches `{kind}` via {call_path}"
            ),
            import: Some(site.source_callee.clone()),
            target: Some(format!("{kind}: {call_path}")),
        });
    }
    Ok(findings)
}
