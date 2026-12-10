//! Configured coverage producers require an assertion reachable in the canonical graph.
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::graph::{
    CallRoot, DepGraph, EdgeKind, KnownCallTargetRef, NodeId, ResolvedCallSite, TsFactLookup,
};
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use crate::fx::{FxHashMap, FxHashSet};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;
mod builtin_tables;
mod builtins;
pub(in crate::codebase::rules) mod config;
mod external;
mod ownership;
mod producer_selection;
mod source_failures;
mod traversal;
mod uncertainty;
use config::Options;
pub(crate) use ownership::ownership_edges;
pub const RULE_ID: &str = "coverage-producer-assertion-owner";

pub(crate) fn check(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    facts: &dyn TsFactLookup,
    sources: &crate::codebase::ts_source::SourceStore,
    session: Option<&AnalysisSession>,
) -> Result<AnalysisDiagnostics> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    let mut diagnostics = AnalysisDiagnostics::default();
    // Group existing occurrences once; each producer only visits its reachable owners.
    let mut table_roots = Vec::new();
    let mut sites: FxHashMap<NodeId, Vec<&ResolvedCallSite>> = FxHashMap::default();
    let replaced: FxHashSet<_> = graph
        .assertion_call_sites()
        .iter()
        .map(|site| {
            (
                &site.file,
                site.caller_id,
                site.offset,
                site.invocation,
                &site.source_callee,
            )
        })
        .collect();
    for site in graph
        .resolved_call_sites()
        .iter()
        .filter(|site| {
            !replaced.contains(&(
                &site.file,
                site.caller_id,
                site.offset,
                site.invocation,
                &site.source_callee,
            ))
        })
        .chain(graph.assertion_call_sites())
    {
        let caller = source(site);
        if graph.forwarded_assertion_sites(site).iter().any(|site| site.table_members.is_some()) {
            table_roots.push(caller.clone());
        }
        sites.entry(caller).or_default().push(site);
    }
    // A cutoff preserves possible table obligations even before the table is
    // visited. Preflight reachability uses only canonical execution edges.
    let table_edges = [EdgeKind::Call, EdgeKind::AssertionOwner].into_iter().collect();
    let table_paths: FxHashSet<_> = graph.dependents_of(&table_roots, None, Some(&table_edges))
        .into_iter().map(|entry| entry.node).chain(table_roots).collect();
    let call_index = builtins::CallIndex::new(&sites, facts);
    for application in config.rule_applications(RULE_ID) {
        let options: Options = application.try_rule_options()?;
        options.validate()?;
        let policy = config.effective_rule_analysis(application)?.unanalyzable;
        let contracts = ownership::resolve(&root, &options, graph, facts)?;
        let filter = super::path_filter::RulePathFilter::new(&root, config, application)?;
        let producers = producer_selection::resolve(&options, &root, graph, facts, &filter);
        let declaration_files = producer_selection::declaration_files(&producers);
        for (producer, node) in producers {
            let node = node?;
            let outcome = traversal::analyze(
                &node,
                &options,
                graph,
                facts,
                (&sites, &call_index),
                (&contracts, &table_paths),
            );
            source_failures::require_sources(&root, &outcome)
                .inspect_err(|_| producer_selection::record_gaps(session, &declaration_files))?;
            let reason = if outcome.uncertain() {
                outcome.reason(&root)
            } else if !outcome.missing_members.is_empty() {
                let members = outcome.missing_members.iter()
                    .map(|member| member.display_name(&root))
                    .collect::<Vec<_>>().join(", ");
                format!("runner table members have no reachable assertion owner ({members}); call an assertion-bearing helper from each member")
            } else if !outcome.assertion {
                "coverage producer has no reachable assertion owner; executing code alone does not validate behavior; call an assertion-bearing helper or configure a genuine ownership contract".to_string()
            } else {
                continue;
            };
            let reason = match application.message.as_deref() {
                Some(message) if outcome.uncertain() => format!("{message}; {reason}"),
                Some(message) => message.to_string(),
                None => reason,
            };
            let finding = RuleFinding {
                rule: RULE_ID.to_string(),
                file: relative_slash_path(&root, node.as_file().expect("callable file")),
                line: declaration_line(&node, sources),
                message: format!("{}: {}#{}", reason, producer.file, producer.symbol),
                import: None,
                target: Some(producer.symbol.clone()),
                causes: if outcome.uncertain() {
                    outcome.finding_causes(&root)
                } else {
                    Vec::new()
                },
                uncovered_lines: Vec::new(),
            };
            if outcome.uncertain() {
                diagnostics.unanalyzable(policy, finding);
            } else {
                diagnostics.findings.push(finding);
            }
        }
    }
    Ok(diagnostics)
}
pub(super) fn source(site: &ResolvedCallSite) -> NodeId {
    match (site.caller.as_deref(), site.caller_id) {
        (None, _) => NodeId::file(&site.file),
        (Some(symbol), Some(id)) => NodeId::callable(&site.file, symbol, id),
        (Some(symbol), None) => NodeId::symbol(&site.file, symbol),
    }
}
pub(super) fn eligible(site: &ResolvedCallSite, facts: &dyn TsFactLookup) -> bool {
    // Canonical collection verifies class ownership for constructor membership;
    // its bridge executes on construction, unlike reference-only callbacks/members.
    let bridge = crate::codebase::dependencies::graph::is_constructor_bridge(
        site.invocation,
        &site.source_callee,
    );
    if !bridge
        && !site.is_unresolved_inline_getter()
        && !matches!(
            site.invocation,
            crate::codebase::dependencies::extract::InvocationKind::Call
                | crate::codebase::dependencies::extract::InvocationKind::Construct
        )
    {
        return false;
    }
    facts
        .get_ts_facts(&site.file)
        .is_some_and(|facts| !failed(facts) && (bridge || site.is_reachable(facts)))
}

pub(super) fn generator(node: &NodeId, facts: &dyn TsFactLookup) -> bool {
    matches!(node, NodeId::Symbol { file, callable_id: Some(id), .. }
        if facts.get_ts_facts(file).is_some_and(|file| file.value_flow.generator_callables.contains(id)))
}
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;

fn declaration_line(node: &NodeId, sources: &crate::codebase::ts_source::SourceStore) -> usize {
    let offset = match node {
        NodeId::Symbol {
            callable_id: Some(id),
            ..
        } => id.0 as usize,
        _ => 0,
    };
    sources
        .read_source_path(node.as_file().expect("callable file"))
        .map(|source| {
            source
                .bytes()
                .take(offset)
                .filter(|byte| *byte == b'\n')
                .count()
                + 1
        })
        .unwrap_or(1)
}

pub(super) fn failed(facts: &crate::codebase::ts_source::facts::TsFileFacts) -> bool {
    facts.parse_error.is_some() || facts.operational_error.is_some() || facts.fatal_parse_error
}
pub(super) fn unavailable(file: &Path, facts: &dyn TsFactLookup) -> bool {
    facts.get_ts_facts(file).is_none_or(failed)
}
