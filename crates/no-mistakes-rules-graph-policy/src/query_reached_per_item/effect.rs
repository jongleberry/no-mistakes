use super::{
    allow, callback_params, candidate_policy,
    config::{self, Sinks},
    prerequisites, traces, EffectCheck, SINK_SITES_METRIC,
};
use anyhow::Result;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use std::collections::BTreeSet;
use traces::{build_finding, prefer_nontransaction, select_transitive_reach, Reach, SiteFinding};

pub(super) fn check_effect(
    ctx: &EffectCheck<'_>,
    kind: &str,
    findings: &mut Vec<traces::Pending>,
) -> Result<()> {
    let effect = &ctx.config.effects[kind];
    let configured_sinks = Sinks::new(effect, ctx.graph);
    let resolved_sites = ctx.graph.resolved_call_sites();
    if let Some(observer) = no_mistakes_core::diagnostics::current() {
        observer.increment(SINK_SITES_METRIC, resolved_sites.len() as u64);
    }
    let (sinks, excluded) = candidate_policy::sink_sites(resolved_sites, &configured_sinks, effect);
    let policy = candidate_policy::CandidatePolicy {
        sinks: &configured_sinks,
        options: ctx.options,
        effect,
        excluded: &excluded,
    };
    let mut candidates: Vec<_> = ctx
        .scoped_sites
        .iter()
        .copied()
        .filter(|(site, position)| policy.includes(site, position))
        .collect();
    let callback_sinks = callback_params::CallbackSinks {
        current: &configured_sinks,
        known_imports: ctx.known_imports,
    };
    let other_sinks = config::other_sinks(ctx.config, ctx.options, kind, ctx.graph);
    let effect_params = ctx.param_index.for_effect(
        ctx.graph,
        ctx.facts,
        &configured_sinks,
        &other_sinks,
        &excluded,
        ctx.options.exempt_capped_cursor_page_reads,
    );
    let mut arg_candidates = effect_params.collect_candidates(
        ctx.graph,
        ctx.facts,
        ctx.filter,
        callback_sinks,
        effect,
        &excluded,
    );
    let table_scope = callback_params::TableScope {
        graph: ctx.graph,
        facts: ctx.facts,
        index: ctx.param_index,
        sinks: &configured_sinks,
        effect,
        excluded: &excluded,
        file_indexes: Default::default(),
    };
    let (tables, received) = table_scope.candidates(ctx.table_calls, ctx.options, ctx.filter);
    arg_candidates.extend(
        callback_params::Receivers {
            scope: &table_scope,
            params: &effect_params,
            filter: ctx.filter,
            sinks: callback_sinks,
        }
        .candidates(ctx.table_calls, received),
    );
    prerequisites::require_nodes(
        ctx.graph,
        tables.iter().flat_map(|table| table.nodes()),
        &excluded,
        ctx.session,
    )?;
    prerequisites::require_reachable(
        ctx.graph,
        candidates.iter().map(|(site, _)| (*site, None)).chain(
            arg_candidates
                .iter()
                .flat_map(|candidate| candidate.prerequisite_inputs()),
        ),
        &excluded,
        ctx.session,
    )?;
    candidates.retain(|(_, position)| !position.bounded_batch);
    let mut roots: Vec<_> = candidates
        .iter()
        .flat_map(|(site, _)| site.target_nodes().cloned())
        .chain(
            arg_candidates
                .iter()
                .flat_map(|c| c.effect_roots().cloned()),
        )
        .chain(
            tables
                .iter()
                .flat_map(|table| table.nodes().iter().cloned()),
        )
        .collect();
    roots.sort();
    roots.dedup();
    roots.retain(|node| excluded.binary_search(node).is_err());
    let reachable = traces::reachable(ctx.graph, &roots, &sinks, &excluded);
    let message = ctx.application.with_message("per-item call reaches a configured effect sink; batch the helper, merge the lookup, or add a justified suppression".to_owned());
    let message = message.as_str();
    let mut reported_offsets = BTreeSet::new();
    for (site, position) in candidates {
        if effect_params.suppresses_callee_body(
            ctx.facts,
            site,
            position.offset,
            ctx.filter,
            effect,
        ) {
            continue;
        }
        let direct = configured_sinks.match_site(site).map(|transaction| Reach {
            path: vec![site.source_callee.to_string()],
            cross_file_hops: 0,
            transaction,
        });
        let transitive = if ctx.graph.skips_all_binding_calls(site) {
            None
        } else {
            select_transitive_reach(&site.file, site.target_nodes(), &excluded, &reachable)
        };
        let reach = if site.targets().len() > 1 {
            direct
                .into_iter()
                .chain(transitive)
                .reduce(prefer_nontransaction)
        } else {
            direct.or(transitive)
        };
        let Some(reach) = reach else {
            continue;
        };
        let file = relative_slash_path(ctx.root, &site.file);
        if ctx.audit.usage.suppress(
            ctx.options
                .allow
                .iter()
                .map(|entry| allow::matches(entry, &file, site, position.line)),
        ) {
            continue;
        }
        reported_offsets.insert((site.file.to_path_buf(), position.offset));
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
        root: ctx.root,
        options: ctx.options,
        audit: ctx.audit,
        kind,
        message,
        rule_message: ctx.application.message.as_deref(),
        sources: ctx.sources,
        index: ctx.param_index,
        excluded: &excluded,
        reachable: &reachable,
        reported_offsets: &reported_offsets,
        session: ctx.session,
        table_calls: ctx.table_calls,
    };
    callback_params::emit_findings(&emit, arg_candidates, findings);
    callback_params::emit_table_calls(&emit, tables, ctx.unanalyzable, findings);
    if ctx.options.check_recursion {
        super::recursion::check_recursion(
            ctx,
            kind,
            &configured_sinks,
            &sinks,
            &excluded,
            &mut reported_offsets,
            findings,
        )?;
    }
    Ok(())
}
