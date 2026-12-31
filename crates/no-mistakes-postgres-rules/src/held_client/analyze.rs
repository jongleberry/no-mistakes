use super::external::allowed_external_calls;
use super::factory_holds::is_factory_client_call;
use super::helpers::HelperResolver;
use super::holds::{
    active_client_names, active_holds, collect_held_callbacks, collect_held_checkouts,
};
use super::local_sites::{
    direct_hit, guard_suppresses, make_finding, MSG_SAME_FILE_EXTERNAL, MSG_SAME_FILE_POOL,
};
use super::local_sites_guards::Effect;
use super::mappers::Holder;
use super::model::{CallTarget, FileId, ProjectProjection};
use super::options::CompiledOptions;
use super::pool_use::Reach;
use super::pools::PoolResolver;
use super::summaries::SummaryIndex;
use super::{TARGET_EXTERNAL_CALL, TARGET_HELD_POOL_QUERY};
use no_mistakes_rule_kernel::allow_usage::AllowUsage;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rustc_hash::FxHashSet;

const MSG_PASSED_POOL: &str = "Imported helper queries or connects on the held pool while a client from that pool is checked out. Pass the transaction client into the helper, or run it after the transaction finishes.";
const MSG_CLOSURE_POOL: &str = "Imported helper queries or connects on the held pool through a closure while a client from that pool is checked out. Pass the transaction client into the helper, or run it after the transaction finishes.";
const MSG_EXTERNAL_CALL: &str = "Imported helper performs an external call while a pooled client is checked out. Move the external call outside the transaction or release the client first.";

pub(super) fn collect_findings(
    project: &ProjectProjection,
    options: &CompiledOptions,
    pools: &PoolResolver<'_>,
    summaries: &mut SummaryIndex<'_>,
    selected_files: &FxHashSet<FileId>,
    (custom_message, usage): (Option<&str>, Option<&AllowUsage>),
) -> Vec<RuleFinding> {
    let helpers = HelperResolver::build(project, options);
    let mut findings = Vec::new();
    let mut ordered_files: Vec<FileId> = selected_files.iter().copied().collect();
    ordered_files.sort_unstable();

    for file_id in ordered_files {
        let file = project.file(file_id);
        super::report_unknown_arguments(project, &helpers, file_id, &mut findings);
        let held_callbacks = collect_held_callbacks(project, &helpers, pools, summaries, file_id);
        let held_checkouts = collect_held_checkouts(project, &helpers, pools, summaries, file_id);
        if held_callbacks.is_empty() && held_checkouts.is_empty() {
            continue;
        }
        let mut reported = FxHashSet::default();
        let mut reported_mappers = FxHashSet::default();
        let holder = Holder {
            file: file_id,
            callbacks: &held_callbacks,
            checkouts: &held_checkouts,
        };
        for site in &file.call_sites {
            let (has_active_hold, held_pools) =
                active_holds(site, &held_callbacks, &held_checkouts);
            if !has_active_hold || is_factory_client_call(site, &held_checkouts) {
                continue;
            }
            // A configured helper's callers already hold their callbacks, so its own
            // typed pool would report the same calls a second time.
            if helpers.runs_own_callback(project, file_id, site)
                && pools.only_typed_hold(site, &held_pools, &held_callbacks, &held_checkouts)
            {
                continue;
            }
            let callback_hold = site.caller_id.and_then(|id| held_callbacks.get(&id));
            // Overlap can deadlock a deferred pool query even when the
            // callback never consumes the result of a network request.
            let joined = site.awaited
                || (callback_hold.is_some()
                    && site.callback_join
                    && !file.detached_results.contains(&(site.offset, site.end)));
            let direct = direct_hit(project, options, pools, file_id, site, &held_pools, joined);
            if let Some((target, body)) = direct {
                if reported.insert((site.offset, target)) {
                    findings.push(make_finding(&file.path, site, target, body, custom_message));
                }
            }
            for (target, body) in holder.mapper_hits(
                pools,
                summaries,
                (site, joined),
                &mut reported_mappers,
                usage,
            ) {
                findings.push(make_finding(&file.path, site, target, body, custom_message));
            }
            let CallTarget::RepoCallable { callee, .. } = &site.target else {
                if let Some(usage) = usage.filter(|_| {
                    joined
                        && direct.is_none()
                        && !reported.contains(&(site.offset, TARGET_EXTERNAL_CALL))
                }) {
                    for index in allowed_external_calls(project, options, file_id, site) {
                        usage.mark(index);
                    }
                }
                continue;
            };
            if let Some((target, body)) = holder.factory_overlap(pools, site, *callee, summaries) {
                if reported.insert((site.offset, target)) {
                    findings.push(make_finding(&file.path, site, target, body, custom_message));
                }
            }
            let same_file = callee.file == file_id;
            let reach = Reach::call(file_id, *callee, site);

            let pool_reason = held_pools.iter().find_map(|&held_pool| {
                let in_callback = callback_hold.is_some_and(|cb| cb.pools.contains(&held_pool));
                let summary = summaries
                    .summarize(*callee, site.awaited || (in_callback && site.callback_join));
                let passes_held = summary.queried_params.iter().any(|&param_idx| {
                    site.spread_at.is_none_or(|spread| param_idx < spread)
                        && site.arguments.get(param_idx).is_some_and(|arg| {
                            pools.held_pool(file_id, site.caller_id, arg) == Some(held_pool)
                        })
                });
                if passes_held {
                    Some(if same_file {
                        MSG_SAME_FILE_POOL
                    } else {
                        MSG_PASSED_POOL
                    })
                } else if summary.queries(pools, reach, held_pool).any(|queried| {
                    !(same_file && !in_callback && {
                        let names = active_client_names(site, &held_checkouts, Some(held_pool));
                        guard_suppresses(
                            file,
                            site,
                            *callee,
                            &names,
                            &held_checkouts,
                            summaries,
                            Effect::Pool(queried),
                        )
                    })
                }) {
                    Some(if same_file {
                        MSG_SAME_FILE_POOL
                    } else {
                        MSG_CLOSURE_POOL
                    })
                } else {
                    None
                }
            });
            if let Some(body) = pool_reason {
                if reported.insert((site.offset, TARGET_HELD_POOL_QUERY)) {
                    findings.push(make_finding(
                        &file.path,
                        site,
                        TARGET_HELD_POOL_QUERY,
                        body,
                        custom_message,
                    ));
                }
            }
            let external_body = if same_file {
                MSG_SAME_FILE_EXTERNAL
            } else {
                MSG_EXTERNAL_CALL
            };
            if joined && !reported.contains(&(site.offset, TARGET_EXTERNAL_CALL)) {
                let summary = summaries.summarize(*callee, true);
                let all_names = active_client_names(site, &held_checkouts, None);
                let mut guarded = |effect| {
                    same_file
                        && callback_hold.is_none()
                        && guard_suppresses(
                            file,
                            site,
                            *callee,
                            &all_names,
                            &held_checkouts,
                            summaries,
                            effect,
                        )
                };
                if summary.has_external_call && !guarded(Effect::External) {
                    reported.insert((site.offset, TARGET_EXTERNAL_CALL));
                    findings.push(make_finding(
                        &file.path,
                        site,
                        TARGET_EXTERNAL_CALL,
                        external_body,
                        custom_message,
                    ));
                } else if let Some(usage) = usage {
                    for index in summary.allowed_external_calls {
                        if !guarded(Effect::AllowedExternal(index)) {
                            usage.mark(index);
                        }
                    }
                }
            }
        }
    }
    findings
}
