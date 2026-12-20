use super::config::Selection;
use super::RULE_ID;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::{CallRoot, DepGraph, NodeId};
use crate::codebase::rules::allow_audit::AllowAudit;
use crate::codebase::rules::call_site_allow;
use crate::codebase::rules::query_reached_per_item::config::Sinks;
use crate::codebase::rules::query_reached_per_item::traces::{node_label, source_node};
use super::trace::{ranks_before, trace_root, SinkHit, SinkMap, SinkPath};
use crate::codebase::rules::RuleFinding;
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rules_quality::entrypoint_effect_barrier::Options;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[expect(
    clippy::too_many_arguments,
    reason = "analysis borrows the prepared graph, facts, selection, and audit as independent request-scoped inputs"
)]
pub(super) fn analyze(
    root: &Path,
    application: &crate::config::v2::schema::RuleDef,
    options: &Options,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    facts: &CheckFactMap,
    selection: &Selection,
    audit: &AllowAudit,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
) -> Result<Vec<RuleFinding>> {
    let matchers = options
        .effects
        .iter()
        .map(|kind| {
            (
                kind.as_str(),
                Sinks::new(&config.effects[kind], graph),
            )
        })
        .collect::<Vec<_>>();
    let mut sinks: SinkMap<'_> = BTreeMap::new();
    for site in graph.resolved_call_sites() {
        for (kind, matcher) in &matchers {
            if matcher.match_site(site).is_some() {
                sinks.entry(source_node(site)).or_default().push(SinkHit {
                    site,
                    kind,
                });
            }
        }
    }
    if sinks.is_empty() {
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
    let sink_nodes = sinks.keys().collect::<crate::fx::FxHashSet<_>>();
    let excluded_nodes = selection.excluded.iter().collect::<crate::fx::FxHashSet<_>>();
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
    super::prerequisites::require_reachable(
        graph,
        selection.entrypoint_files.iter().chain(
            traces
                .iter()
                .flat_map(|trace| trace.reached.iter().filter_map(NodeId::as_file))
                .map(Path::to_path_buf)
                .collect::<Vec<_>>()
                .iter(),
        ),
        session,
    )?;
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
    let base_message = application.message.as_deref().unwrap_or(
        "request handler reaches a configured effect without passing through a configured barrier; route through the barrier or add a justified allowance",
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

