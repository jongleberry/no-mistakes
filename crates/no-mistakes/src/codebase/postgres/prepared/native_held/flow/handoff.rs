//! A Go connection that a call receives, and the requests that follow.
use super::super::model::{CallIr, Effect, NativeLang, Site, SiteKind};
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
    for &(id, effect) in &passed {
        // A helper that is read may give the connection back before its own request.
        if matches!(effect, Some(Effect::ReleasesDuring | Effect::Unknown)) {
            st.deferred.handed.insert(id);
        }
    }
    eval_call(lang, call, st, sites);
    for (id, effect) in passed {
        match effect {
            Some(Effect::ReleasesDuring | Effect::ReleasesAtReturn) => {
                st.deferred.given_back.insert(id);
            }
            // The call cannot be read.
            None => {
                st.deferred.handed.insert(id);
            }
            Some(Effect::Keeps | Effect::Unknown) => {}
        }
    }
}

/// Evaluates a Go request whose result is assigned.
pub(super) fn eval_request(lang: NativeLang, call: &CallIr, st: &State, sites: &mut Vec<Site>) {
    let from = sites.len();
    PackageIo::of_call(call).record(lang, call, st, sites);
    judge(st, sites, from);
}

/// The checkouts that `call` receives, each with what the helper does when it is in the package.
fn received(call: &CallIr, st: &mut State) -> Vec<(usize, Option<Effect>)> {
    let helper = call.local_name.as_ref();
    let effects = helper.and_then(|name| st.handoffs.get(name).cloned());
    let mut passed = Vec::new();
    for (index, arg) in call.arg_names.iter().enumerate() {
        let Some(arg) = arg else {
            continue;
        };
        let effect = effects
            .as_ref()
            .map(|all| all.get(index).copied().unwrap_or(Effect::Unknown));
        passed.extend(targets(st, arg).into_iter().map(|id| (id, effect)));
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
    if !st
        .held
        .keys()
        .all(|id| ended.contains(id) || handed.contains(id))
    {
        return;
    }
    for site in &mut sites[from..] {
        if let Some(modules) = modules(&site.kind) {
            site.kind = SiteKind::MaybeReleased { modules };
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
