use super::helpers::HelperResolver;
use super::holds::{
    active_client_names, active_held_pools, collect_held_callbacks, collect_held_checkouts,
};
use super::local_sites::{
    direct_hit, guard_suppresses, MSG_SAME_FILE_EXTERNAL, MSG_SAME_FILE_POOL,
};
use super::model::{CallSite, CallTarget, FileId, ProjectProjection};
use super::options::CompiledOptions;
use super::pools::{ExprResolution, PoolResolver};
use super::summaries::SummaryIndex;
use super::{RULE_ID, TARGET_EXTERNAL_CALL, TARGET_HELD_POOL_QUERY};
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
    custom_message: Option<&str>,
) -> Vec<RuleFinding> {
    let helpers = HelperResolver::build(project, options);
    let mut findings = Vec::new();
    let mut ordered_files: Vec<FileId> = selected_files.iter().copied().collect();
    ordered_files.sort_unstable();

    for file_id in ordered_files {
        let file = project.file(file_id);
        let held_callbacks = collect_held_callbacks(project, &helpers, pools, file_id);
        let held_checkouts = collect_held_checkouts(project, pools, file_id);
        if held_callbacks.is_empty() && held_checkouts.is_empty() {
            continue;
        }
        let mut reported = FxHashSet::default();
        for site in &file.call_sites {
            let held_pools = active_held_pools(site, &held_callbacks, &held_checkouts);
            if held_pools.is_empty() {
                continue;
            }
            let callback_pools = site.caller_id.and_then(|id| held_callbacks.get(&id));
            let joined = site.awaited || (callback_pools.is_some() && site.callback_join);
            if let Some((target, body)) =
                direct_hit(project, options, pools, file_id, site, &held_pools, joined)
            {
                if reported.insert((site.offset, target)) {
                    findings.push(make_finding(&file.path, site, target, body, custom_message));
                }
            }
            let CallTarget::RepoCallable { callee, .. } = &site.target else {
                continue;
            };
            let same_file = callee.file == file_id;
            let all_names = active_client_names(site, &held_checkouts, None);

            let pool_reason = held_pools.iter().find_map(|&held_pool| {
                let callback_hold = callback_pools.is_some_and(|pools| pools.contains(&held_pool));
                let summary = summaries.summarize(
                    *callee,
                    site.awaited || (callback_hold && site.callback_join),
                );
                let passes_held = summary.queried_params.iter().any(|&param_idx| {
                    site.spread_at.is_none_or(|spread| param_idx < spread)
                        && site.arguments.get(param_idx).is_some_and(|arg| {
                            pools.resolve_expr(file_id, site.caller_id, arg)
                                == ExprResolution::Pool(held_pool)
                        })
                });
                if passes_held {
                    Some(if same_file {
                        MSG_SAME_FILE_POOL
                    } else {
                        MSG_PASSED_POOL
                    })
                } else if summary.queried_pools.contains(&held_pool)
                    && !(same_file && !callback_hold && {
                        let names = active_client_names(site, &held_checkouts, Some(held_pool));
                        guard_suppresses(
                            file,
                            site,
                            *callee,
                            &names,
                            &held_checkouts,
                            summaries,
                            Some(held_pool),
                        )
                    })
                {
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
            let suppress_external = same_file
                && callback_pools.is_none()
                && guard_suppresses(
                    file,
                    site,
                    *callee,
                    &all_names,
                    &held_checkouts,
                    summaries,
                    None,
                );
            if joined
                && summaries.summarize(*callee, true).has_external_call
                && !suppress_external
                && reported.insert((site.offset, TARGET_EXTERNAL_CALL))
            {
                findings.push(make_finding(
                    &file.path,
                    site,
                    TARGET_EXTERNAL_CALL,
                    external_body,
                    custom_message,
                ));
            }
        }
    }
    findings
}

fn make_finding(
    file_path: &str,
    site: &CallSite,
    target: &str,
    body: &str,
    custom_message: Option<&str>,
) -> RuleFinding {
    let message =
        custom_message.map_or_else(|| body.to_owned(), |prefix| format!("{prefix}: {body}"));
    RuleFinding {
        rule: RULE_ID.to_owned(),
        file: file_path.to_owned(),
        line: site.line as usize,
        message,
        import: Some(site.source_callee.clone()),
        target: Some(target.to_owned()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}
