use super::helpers::HelperResolver;
use super::model::{ArgExpr, CallTarget, FileId, PoolId, ProjectProjection};
use super::options::CompiledOptions;
use super::pools::{ExprResolution, PoolResolver};
use super::summaries::SummaryIndex;
use super::{RULE_ID, TARGET_HELD_POOL_QUERY};
use no_mistakes_rule_kernel::finding::RuleFinding;
use rustc_hash::{FxHashMap, FxHashSet};

const MSG_PASSED_POOL: &str = "Imported helper queries or connects on the held pool while a client from that pool is checked out. Pass the transaction client into the helper, or run it after the transaction finishes.";
const MSG_CLOSURE_POOL: &str = "Imported helper queries or connects on the held pool through a closure while a client from that pool is checked out. Pass the transaction client into the helper, or run it after the transaction finishes.";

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
        if held_callbacks.is_empty() {
            continue;
        }
        let mut reported_offsets = FxHashSet::default();
        for site in &file.call_sites {
            let Some(caller_id) = site.caller_id else {
                continue;
            };
            let Some(held_pools) = held_callbacks.get(&caller_id) else {
                continue;
            };
            let CallTarget::RepoCallable { callee, .. } = &site.target else {
                continue;
            };
            if callee.file == file_id {
                continue;
            }
            let summary = summaries.summarize(*callee);
            let reason = held_pools.iter().find_map(|&held_pool| {
                let passes_held = summary.queried_params.iter().any(|&param_idx| {
                    site.spread_at.is_none_or(|spread| param_idx < spread)
                        && site.arguments.get(param_idx).is_some_and(|arg| {
                            pools.resolve_expr(file_id, Some(caller_id), arg)
                                == ExprResolution::Pool(held_pool)
                        })
                });
                if passes_held {
                    Some(MSG_PASSED_POOL)
                } else if summary.queried_pools.contains(&held_pool) {
                    Some(MSG_CLOSURE_POOL)
                } else {
                    None
                }
            });
            if let Some(body) = reason {
                if reported_offsets.insert(site.offset) {
                    let message = custom_message
                        .map_or_else(|| body.to_owned(), |prefix| format!("{prefix}: {body}"));
                    findings.push(RuleFinding {
                        rule: RULE_ID.to_owned(),
                        file: file.path.clone(),
                        line: site.line as usize,
                        message,
                        import: Some(site.source_callee.clone()),
                        target: Some(TARGET_HELD_POOL_QUERY.to_owned()),
                        causes: Vec::new(),
                        uncovered_lines: Vec::new(),
                    });
                }
            }
        }
    }
    findings
}

fn collect_held_callbacks(
    project: &ProjectProjection,
    helpers: &HelperResolver,
    pools: &PoolResolver<'_>,
    file_id: FileId,
) -> FxHashMap<u32, FxHashSet<PoolId>> {
    let file = project.file(file_id);
    let mut held: FxHashMap<u32, FxHashSet<PoolId>> = FxHashMap::default();
    for site in &file.call_sites {
        let Some(slots) = helpers.resolve(project, file_id, site) else {
            continue;
        };
        if site
            .spread_at
            .is_some_and(|s| s <= slots.callback_argument || s <= slots.pool_argument)
        {
            continue;
        }
        let Some(ArgExpr::Callable(callback_id)) = site.arguments.get(slots.callback_argument)
        else {
            continue;
        };
        if file.generator_callables.contains(callback_id) {
            continue;
        }
        let Some(pool_arg) = site.arguments.get(slots.pool_argument) else {
            continue;
        };
        if let ExprResolution::Pool(pool_id) = pools.resolve_expr(file_id, site.caller_id, pool_arg)
        {
            held.entry(*callback_id).or_default().insert(pool_id);
        }
    }
    held
}
