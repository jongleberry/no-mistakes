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
mod occurrences;
mod ownership;
mod producer_selection;
mod source_failures;
mod table_paths;
mod traversal;
mod uncertainty;
use config::Options;
use occurrences::{eligible, failed, generator, source, unavailable};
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
        if graph
            .forwarded_assertion_sites(site)
            .iter()
            .any(|site| site.table_members.as_ref().is_some_and(|members| !members.is_empty()))
            || (eligible(site, facts)
                && graph
                    .assertion_inputs(site)
                    .iter()
                    .any(|(_, input)| input.has_table_members()))
        {
            table_roots.push((caller.clone(), site));
        }
        sites.entry(caller).or_default().push(site);
    }
    let call_index = builtins::CallIndex::new(&sites, facts);
    let mut applications = Vec::new();
    let mut producer_roots = Vec::new();
    for application in config.rule_applications(RULE_ID) {
        let options: Options = application.try_rule_options()?;
        options.validate()?;
        let filter = super::path_filter::RulePathFilter::new(&root, config, application)?;
        let producers = producer_selection::resolve(&options, &root, graph, facts, &filter);
        producer_roots.extend(producers.iter().filter_map(|(_, node)| node.as_ref().ok()).cloned());
        let contracts = ownership::resolve(&root, &options, graph, facts)?;
        applications.push((application, options, producers, contracts));
    }
    let contracts = applications
        .iter()
        .flat_map(|(_, _, _, contracts)| contracts.iter())
        .collect::<Vec<_>>();
    let producer_scope = table_paths::producer_scope(graph, &producer_roots, &contracts)?;
    // A configured assertion ends traversal. Share the reverse projection
    // only across applications with the same assertion selectors.
    let mut projections = FxHashMap::default();
    for (application, options, producers, contracts) in applications {
        let table_paths = match projections.entry(options.assertions.clone()) {
            std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::hash_map::Entry::Vacant(entry) => {
                let roots = table_roots
                    .iter()
                    .filter(|(_, site)| !options.terminal_assertion(site, facts))
                    .map(|(caller, _)| caller.clone())
                    .collect();
                entry.insert(table_paths::executable_dependents(
                    |target| graph.dependents_of_node(target),
                    facts, roots, &producer_scope, (graph, &sites), &options,
                    |caller| {
                        let occurrences = sites.get(caller).map_or(&[][..], Vec::as_slice);
                        table_paths::executable_targets(facts, occurrences, &call_index, &options)
                    },
                )?)
            }
        };
        let policy = config.effective_rule_analysis(application)?.unanalyzable;
        let declaration_files = producer_selection::declaration_files(&producers);
        for (producer, node) in producers {
            let node = node?;
            let outcome = traversal::analyze(
                &node,
                &options,
                graph,
                facts,
                (&sites, &call_index),
                (&contracts, table_paths),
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
