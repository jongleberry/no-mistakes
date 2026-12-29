//! Per-item policies project parser-owned positions and canonical call traces.
mod prerequisites;
use no_mistakes_rule_kernel::finding::RuleFinding;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::{DepGraph, NodeId, ResolvedCallSite, TsFactLookup};
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use std::collections::BTreeSet;
use std::path::Path;
use super::call_site_allow as allow;
mod accounting;
mod callback_params;
mod candidate_policy;
mod candidates;
#[doc(hidden)]
pub mod config;
#[doc(hidden)]
pub mod languages;
pub(in crate::codebase::rules) mod traces;
pub(crate) use config::graph_plan;
use config::{exempt, Options, Sinks};
use traces::{
    build_finding, prefer_nontransaction, select_transitive_reach, source_node, Reach, SiteFinding,
};
pub const RULE_ID: &str = "query-reached-per-item";
const SINK_SITES_METRIC: &str = "query_reached_per_item.sink_sites";
pub(crate) fn check_with_graph_and_session(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    facts: &CheckFactMap,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    suppressed: &mut Vec<no_mistakes_rule_kernel::suppression::SuppressedFinding>,
) -> Result<Vec<RuleFinding>> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    let root = root.as_path();
    let mut findings = Vec::new();
    for application in config.rule_applications(RULE_ID) {
        let options: Options = application.try_rule_options()?;
        config::validate(&options, config)?;
        let filter = allow::filter(root, config, application, sources)?;
        let audit = super::allow_audit::AllowAudit::new_files(
            root,
            config,
            application,
            sources,
            "allow",
            options.allow.len(),
        );
        prerequisites::require_sources(graph, facts, &filter, session)?;
        let scoped_sites = candidates::select(graph, facts, &filter);
        let param_index = callback_params::PerItemParamIndex::build(root, config, graph, facts, session);
        let observer = crate::diagnostics::current();
        let table_calls = callback_params::select_table_calls(graph, facts);
        let unanalyzable = config.effective_rule_analysis(application)?.unanalyzable;
        let effects = if scoped_sites.is_empty() && table_calls.is_empty() && !param_index.has_any() && graph.parse_errors().next().is_none() {
            if let Some(observer) = &observer {
                observer.increment(SINK_SITES_METRIC, 0);
            }
            &[]
        } else {
            options.effects.as_slice()
        };
        let known_imports = callback_params::known_imports(config, effects);
        for kind in effects {
            let effect = &config.effects[kind];
            let configured_sinks = Sinks::new(effect, graph);
            let resolved_sites = graph.resolved_call_sites();
            if let Some(observer) = &observer {
                observer.increment(SINK_SITES_METRIC, resolved_sites.len() as u64);
            }
            let (sinks, excluded) =
                candidate_policy::sink_sites(resolved_sites, &configured_sinks, effect);
            let policy = candidate_policy::CandidatePolicy {
                sinks: &configured_sinks,
                options: &options,
                effect,
                excluded: &excluded,
            };
            let mut candidates: Vec<_> = scoped_sites
                .iter()
                .copied()
                .filter(|(site, position)| policy.includes(site, position))
                .collect();
            let effect_params = param_index.for_effect(
                graph,
                facts,
                effect,
                &excluded,
                options.exempt_capped_cursor_page_reads,
            );
            let mut arg_candidates = effect_params.collect_candidates(
                graph, facts, &filter, callback_params::CallbackSinks { current: &configured_sinks, known_imports: &known_imports }, effect, &excluded,
            );
            let table_scope = callback_params::TableScope {
                graph, facts, index: &param_index, sinks: &configured_sinks, effect, excluded: &excluded,
                file_indexes: Default::default(),
            };
            let (tables, received) = table_scope.candidates(&table_calls, &options, &filter);
            arg_candidates.extend(callback_params::Receivers {
                scope: &table_scope, params: &effect_params, filter: &filter,
                sinks: callback_params::CallbackSinks { current: &configured_sinks, known_imports: &known_imports },
            }.candidates(&table_calls, received));
            prerequisites::require_nodes(graph, tables.iter().flat_map(|table| table.nodes()), &excluded, session)?;
            prerequisites::require_reachable(
                graph,
                candidates
                    .iter()
                    .map(|(site, _)| (*site, None))
                    .chain(arg_candidates.iter().flat_map(|candidate| candidate.prerequisite_inputs())),
                &excluded,
                session,
            )?;
            candidates.retain(|(_, position)| !position.bounded_batch);
            let mut roots: Vec<_> = candidates
                .iter()
                .flat_map(|(site, _)| site.target_nodes().cloned())
                .chain(arg_candidates.iter().flat_map(|c| c.effect_roots().cloned()))
                .chain(tables.iter().flat_map(|table| table.nodes().iter().cloned()))
                .collect();
            roots.sort();
            roots.dedup();
            roots.retain(|node| excluded.binary_search(node).is_err());
            let reachable = traces::reachable(graph, &roots, &sinks, &excluded);
            let message = application.with_message("per-item call reaches a configured effect sink; batch the helper, merge the lookup, or add a justified suppression".to_owned());
            let message = message.as_str();
            let mut reported_offsets = BTreeSet::new();
            for (site, position) in candidates {
                if effect_params.suppresses_callee_body(
                    facts,
                    site,
                    position.offset,
                    &filter,
                    effect,
                ) {
                    continue;
                }
                let direct = configured_sinks.match_site(site).map(|transaction| Reach {
                    path: vec![site.source_callee.clone()],
                    cross_file_hops: 0,
                    transaction,
                });
                let transitive = if graph.skips_all_binding_calls(site) { None } else {
                    select_transitive_reach(&site.file, site.target_nodes(), &excluded, &reachable)
                };
                let reach = if site.targets().len() > 1 {
                    direct.into_iter().chain(transitive).reduce(prefer_nontransaction)
                } else {
                    direct.or(transitive)
                };
                let Some(reach) = reach else { continue; };
                let file = relative_slash_path(root, &site.file);
                if audit.usage.suppress(
                    options.allow.iter().map(|entry| allow::matches(entry, &file, site, position.line)),
                ) {
                    continue;
                }
                reported_offsets.insert((site.file.clone(), position.offset));
                findings.push(build_finding(
                    SiteFinding {
                        file,
                        line: position.line,
                        offset: position.offset,
                        construct: &position.construct,
                        callee: &site.source_callee,
                        kind,
                        caller: site.caller.as_deref(),
                        base_message: message,
                    },
                    &reach,
                ));
            }
            let emit = callback_params::EmitContext {
                root, options: &options, audit: &audit, kind, message,
                rule_message: application.message.as_deref(), sources, index: &param_index,
                excluded: &excluded, reachable: &reachable, reported_offsets: &reported_offsets, session,
                table_calls: &table_calls,
            };
            callback_params::emit_findings(&emit, arg_candidates, &mut findings);
            callback_params::emit_table_calls(&emit, tables, unanalyzable, &mut findings);
        }
        findings.extend(
            allow::finish(root, facts, sources, &filter, &options.allow, &audit)
                .into_iter()
                .chain(languages::collect(root, config, application, &options, &audit, session)?)
                .map(|finding| traces::Pending::new(0, finding)),
        );
    }
    traces::label_findings(&mut findings);
    Ok(callback_params::account_downstream(root, sources, findings, suppressed))
}
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod allow_tests;
#[cfg(test)]
mod tests;
