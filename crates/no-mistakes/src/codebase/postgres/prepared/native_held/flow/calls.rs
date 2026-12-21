//! Helper summaries and call evaluation for native held-client flow.
use super::super::model::{CallIr, FuncIr, NativeLang, Site, SiteKind, StmtIr};
use super::state::{HelperSummary, PoolTarget, State};
use std::collections::BTreeMap;

pub(super) fn summarize_helpers(funcs: &[FuncIr]) -> BTreeMap<String, HelperSummary> {
    let mut map: BTreeMap<String, HelperSummary> = BTreeMap::new();
    for _ in 0..3 {
        let mut changed = false;
        for func in funcs {
            let param_idx: BTreeMap<String, usize> = func.pool_params.iter().cloned().collect();
            let mut summary = HelperSummary::default();
            collect_summary(&func.body, &param_idx, &map, &mut summary);
            if map.get(&func.name) != Some(&summary) {
                map.insert(func.name.clone(), summary);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    map
}

fn collect_summary(
    stmts: &[StmtIr],
    params: &BTreeMap<String, usize>,
    known: &BTreeMap<String, HelperSummary>,
    out: &mut HelperSummary,
) {
    for stmt in stmts {
        match stmt {
            StmtIr::Acquire { pool, .. } | StmtIr::PoolQuery { pool, .. } => {
                if let Some(idx) = params.get(pool) {
                    out.pool_params.insert(*idx);
                }
            }
            StmtIr::ScopedAcquire { pool, body, .. } => {
                if let Some(idx) = params.get(pool) {
                    out.pool_params.insert(*idx);
                }
                collect_summary(body, params, known, out);
            }
            StmtIr::Block { body, .. } | StmtIr::Loop { body } => {
                collect_summary(body, params, known, out);
            }
            StmtIr::Branch { arms, .. } => {
                for arm in arms {
                    collect_summary(arm, params, known, out);
                }
            }
            StmtIr::TryFinally { body, finally_body } => {
                collect_summary(body, params, known, out);
                collect_summary(finally_body, params, known, out);
            }
            StmtIr::Call(call) => {
                for m in &call.external_modules {
                    if !out.external_modules.contains(m) {
                        out.external_modules.push(m.clone());
                    }
                }
                if let Some(name) = &call.local_name {
                    if let Some(callee) = known.get(name) {
                        for idx in &callee.pool_params {
                            if let Some(Some(arg)) = call.arg_names.get(*idx) {
                                if let Some(pidx) = params.get(arg) {
                                    out.pool_params.insert(*pidx);
                                }
                            }
                        }
                        for m in &callee.external_modules {
                            if !out.external_modules.contains(m) {
                                out.external_modules.push(m.clone());
                            }
                        }
                        out.has_unresolved |= callee.has_unresolved;
                    } else if call.external_modules.is_empty() {
                        out.has_unresolved = true;
                    }
                }
            }
            _ => {}
        }
    }
}

pub(super) fn record_pool_conflict(
    lang: NativeLang,
    line: usize,
    callee: &str,
    target: &PoolTarget,
    st: &State,
    sites: &mut Vec<Site>,
) {
    match st.pool_conflicts(target) {
        Some(true) => sites.push(Site {
            lang,
            line,
            callee: callee.to_owned(),
            kind: SiteKind::HeldPoolQuery,
        }),
        None => sites.push(Site {
            lang,
            line,
            callee: callee.to_owned(),
            kind: SiteKind::UncertainPool,
        }),
        Some(false) => {}
    }
}

pub(super) fn eval_call(lang: NativeLang, call: &CallIr, st: &State, sites: &mut Vec<Site>) {
    if st.held.is_empty() {
        return;
    }
    let passes_held = call.arg_names.iter().flatten().any(|arg| {
        st.pools
            .get(arg)
            .is_some_and(|p| st.pool_conflicts(p) != Some(false))
    });
    if let Some(local) = &call.local_name {
        if let Some(summary) = st.helpers.get(local) {
            for idx in &summary.pool_params {
                if let Some(Some(arg)) = call.arg_names.get(*idx) {
                    if let Some(target) = st.pools.get(arg) {
                        record_pool_conflict(lang, call.line, &call.callee, target, st, sites);
                        return;
                    }
                }
            }
            if !summary.external_modules.is_empty() {
                sites.push(Site {
                    lang,
                    line: call.line,
                    callee: call.callee.clone(),
                    kind: SiteKind::External {
                        modules: summary.external_modules.clone(),
                        passes_held_pool: passes_held,
                    },
                });
                return;
            }
            if summary.has_unresolved && passes_held {
                sites.push(Site {
                    lang,
                    line: call.line,
                    callee: call.callee.clone(),
                    kind: SiteKind::UnresolvedHelper,
                });
            }
            return;
        }
    }
    if !call.external_modules.is_empty() {
        sites.push(Site {
            lang,
            line: call.line,
            callee: call.callee.clone(),
            kind: SiteKind::External {
                modules: call.external_modules.clone(),
                passes_held_pool: passes_held,
            },
        });
    } else if passes_held {
        sites.push(Site {
            lang,
            line: call.line,
            callee: call.callee.clone(),
            kind: SiteKind::UnresolvedHelper,
        });
    }
}
