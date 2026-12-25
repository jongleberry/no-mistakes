//! A Go connection that a call receives, and the requests that follow.
use super::super::model::{CallIr, Effect, NativeLang, Param, Requests, Site, SiteKind};
use super::calls::eval_call;
use super::exits::targets;
use super::package_io::PackageIo;
use super::state::State;

/// Evaluates a call, then notes what it does with the connections that it receives.
pub(super) fn eval_handoff(lang: NativeLang, call: &CallIr, st: &mut State, sites: &mut Vec<Site>) {
    let passed = if lang == NativeLang::Go {
        received(call, st)
    } else {
        Vec::new()
    };
    let quiet = before_call(&passed, st);
    eval_call(lang, call, st, sites);
    for id in quiet {
        st.deferred.given_back.remove(&id);
    }
    for (id, param) in passed {
        match param.map(|param| param.effect) {
            Some(Effect::ReleasesDuring | Effect::ReleasesAtReturn) => {
                st.deferred.given_back.insert(id);
            }
            // The call cannot be read, or the helper may have given it back.
            None | Some(Effect::Unknown) => {
                st.deferred.handed.insert(id);
            }
            Some(Effect::Keeps) => {}
        }
    }
}

/// Notes what the requests of the helper find, and returns the connections that are marked as
/// given back only while those are judged.
fn before_call(passed: &[(usize, Option<Param>)], st: &mut State) -> Vec<usize> {
    let held = |id| {
        passed.iter().any(|&(other, param)| {
            other == id && param.is_some_and(|param| param.requests == Requests::Held)
        })
    };
    let mut quiet = Vec::new();
    for &(id, param) in passed {
        let Some(param) = param.filter(|_| !held(id)) else {
            continue;
        };
        let may_release = matches!(param.effect, Effect::ReleasesDuring | Effect::Unknown);
        match param.requests {
            Requests::Released => {
                if st.deferred.given_back.insert(id) {
                    quiet.push(id);
                }
            }
            Requests::Unsure => {
                st.deferred.handed.insert(id);
            }
            // A request that was not seen may follow the release.
            Requests::None if may_release => {
                st.deferred.handed.insert(id);
            }
            Requests::None | Requests::Held => {}
        }
    }
    quiet
}

/// Notes checkouts passed to a Go call that was not lowered as `StmtIr::Call`.
pub(super) fn note_handoff(lang: NativeLang, args: &[String], st: &mut State) {
    if lang != NativeLang::Go {
        return;
    }
    for name in args {
        let ids = targets(st, name);
        st.deferred.handed.extend(ids);
    }
}

/// Evaluates a Go request whose result is assigned.
pub(super) fn eval_request(lang: NativeLang, call: &CallIr, st: &State, sites: &mut Vec<Site>) {
    let from = sites.len();
    PackageIo::of_call(call).record(lang, call, st, sites);
    judge(st, sites, from);
}

/// The checkouts that `call` receives, each with what the helper does when it is in the package.
fn received(call: &CallIr, st: &mut State) -> Vec<(usize, Option<Param>)> {
    let helper = call.local_name.as_ref();
    let params = helper.and_then(|name| st.handoffs.get(name).cloned());
    let mut passed = Vec::new();
    for (index, arg) in call.arg_names.iter().enumerate() {
        let Some(arg) = arg else {
            continue;
        };
        let param = params.as_ref().map(|all| {
            all.get(index).copied().unwrap_or(Param {
                effect: Effect::Unknown,
                requests: Requests::Unsure,
            })
        });
        passed.extend(targets(st, arg).into_iter().map(|id| (id, param)));
    }
    passed
}

/// Takes back the requests reported from `from` on when no connection is certain to be held.
pub(super) fn judge(st: &State, sites: &mut Vec<Site>, from: usize) {
    let ended = &st.deferred.given_back;
    if st.held.keys().all(|id| ended.contains(id)) {
        let found = sites.split_off(from);
        let kept = found
            .into_iter()
            .filter(|site| modules(&site.kind).is_none());
        sites.extend(kept);
        return;
    }
    let handed = &st.deferred.handed;
    let by_call = st
        .held
        .keys()
        .all(|id| ended.contains(id) || handed.contains(id));
    let uncertain = &st.deferred.uncertain;
    if !by_call
        && !st
            .held
            .keys()
            .all(|id| ended.contains(id) || handed.contains(id) || uncertain.contains(id))
    {
        return;
    }
    for site in &mut sites[from..] {
        if let Some(mut modules) = modules(&site.kind) {
            // The bare and the assigned form of one request are one site.
            modules.sort();
            site.kind = SiteKind::MaybeReleased { modules, by_call };
        }
    }
}

/// The modules of a request, which only matters while a connection is held.
fn modules(kind: &SiteKind) -> Option<Vec<String>> {
    match kind {
        SiteKind::External {
            modules,
            passes_held_pool: false,
        }
        | SiteKind::Concurrent { modules } => Some(modules.clone()),
        _ => None,
    }
}
