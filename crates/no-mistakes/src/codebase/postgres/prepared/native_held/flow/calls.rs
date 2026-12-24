//! Call evaluation for native held-client flow.
use super::super::go::is_request;
use super::super::model::{CallIr, NativeLang, Site, SiteKind};
use super::handoff::judge;
use super::pool_target::{pools_overlap, PoolTarget};
use super::state::{HelperSummary, ParamKey, State};

/// Drops repeats, and an unproven acquisition that another path reaches while holding.
pub(super) fn dedup_sites(sites: Vec<Site>) -> Vec<Site> {
    let mut out: Vec<Site> = Vec::with_capacity(sites.len());
    for site in &sites {
        let held_elsewhere = site.kind == SiteKind::UnprovenAcquisition
            && sites.iter().any(|other| {
                other.kind == SiteKind::UncertainPool
                    && (other.line, &other.callee) == (site.line, &site.callee)
            });
        if !held_elsewhere && !out.contains(site) {
            out.push(site.clone());
        }
    }
    out
}

pub(super) fn resolve_call_arg<'a>(call: &'a CallIr, key: &'a ParamKey) -> Option<&'a str> {
    match key {
        ParamKey::Pos(idx, name) => {
            call.arg_names
                .get(*idx)
                .and_then(Option::as_deref)
                .or_else(|| {
                    call.kw_args
                        .iter()
                        .find(|(k, _)| k == name)
                        .and_then(|(_, v)| v.as_deref())
                })
        }
        ParamKey::KwOnly(name) => call
            .kw_args
            .iter()
            .find(|(k, _)| k == name)
            .and_then(|(_, v)| v.as_deref()),
        ParamKey::Global(name) => Some(name.as_str()),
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
    if let Some(local) = &call.local_name {
        if let Some(summary) = st.helpers.get(local) {
            check_aliased_pool_args(lang, call, summary, st, sites);
        }
    }
    if st.held.is_empty() {
        return;
    }
    let passes_held = call.passed_names().any(|arg| {
        st.pools
            .get(arg)
            .is_some_and(|p| st.pool_conflicts(p) != Some(false))
    });
    if let Some(local) = &call.local_name {
        if let Some(summary) = st.helpers.get(local) {
            for key in &summary.pool_params {
                if let Some(arg) = resolve_call_arg(call, key) {
                    if let Some(target) = st.pools.get(arg) {
                        record_pool_conflict(lang, call.line, &call.callee, target, st, sites);
                    }
                }
            }
            if !summary.external_modules.is_empty() {
                let from = sites.len();
                sites.push(Site {
                    lang,
                    line: call.line,
                    callee: call.callee.clone(),
                    kind: SiteKind::External {
                        modules: summary.external_modules.clone(),
                        passes_held_pool: passes_held,
                    },
                });
                // A helper whose external calls are all requests is judged like a request.
                if !summary.calls_others {
                    judge(st, sites, from);
                }
            }
            let from = sites.len();
            summary.package_io.clone().record(lang, call, st, sites);
            judge(st, sites, from);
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
        let from = sites.len();
        sites.push(Site {
            lang,
            line: call.line,
            callee: call.callee.clone(),
            kind: SiteKind::External {
                modules: call.external_modules.clone(),
                passes_held_pool: passes_held,
            },
        });
        // Only a request is judged: other external calls are reported as they were.
        if is_request(call) {
            judge(st, sites, from);
        }
    } else if passes_held {
        sites.push(Site {
            lang,
            line: call.line,
            callee: call.callee.clone(),
            kind: SiteKind::UnresolvedHelper,
        });
    }
}

fn check_aliased_pool_args(
    lang: NativeLang,
    call: &CallIr,
    summary: &HelperSummary,
    st: &State,
    sites: &mut Vec<Site>,
) {
    for (k1, k2) in &summary.internal_pool_pairs {
        if k1 == k2 {
            continue;
        }
        let (Some(a1), Some(a2)) = (resolve_call_arg(call, k1), resolve_call_arg(call, k2)) else {
            continue;
        };
        let (Some(t1), Some(t2)) = (st.pools.get(a1), st.pools.get(a2)) else {
            continue;
        };
        match pools_overlap(t1, t2) {
            Some(true) => sites.push(Site {
                lang,
                line: call.line,
                callee: call.callee.clone(),
                kind: SiteKind::HeldPoolQuery,
            }),
            None => sites.push(Site {
                lang,
                line: call.line,
                callee: call.callee.clone(),
                kind: SiteKind::UncertainPool,
            }),
            Some(false) => {}
        }
    }
}
