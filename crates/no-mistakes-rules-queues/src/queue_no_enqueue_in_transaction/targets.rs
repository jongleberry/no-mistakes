use super::analyze::Context;
use super::host::TransactionRuleHost;
use super::options::Api;
use super::reexports::{self, ResolvedApi};
use crate::call_graph::{CallSiteView, CallTargetKind, KnownTargetRef};
use std::path::Path;

pub(super) type CallKey<'a> = (u32, &'a str);

pub(super) fn exact_target<S: CallSiteView>(site: &S) -> Option<Api<'_>> {
    if !site.alternatives().is_empty() {
        return None;
    }
    match site.target_kind() {
        CallTargetKind::ModuleExport {
            specifier,
            export_path,
        } => Some((specifier, export_path)),
        _ => None,
    }
}

pub(super) fn is_ambiguous<S: CallSiteView>(site: &S) -> bool {
    !site.alternatives().is_empty() || matches!(site.target_kind(), CallTargetKind::Alternatives)
}

pub(super) fn any_candidate_matches<S: CallSiteView>(
    site: &S,
    predicate: impl Fn(Api<'_>) -> bool + Copy,
) -> bool {
    site.targets().any(|candidate| match candidate.target {
        KnownTargetRef::ModuleExport {
            specifier,
            export_path,
            ..
        } => predicate((specifier, export_path)),
        _ => false,
    }) || site
        .alternatives()
        .iter()
        .any(|alt| any_candidate_matches(alt, predicate))
}

pub(super) fn site_key<S: CallSiteView>(site: &S) -> CallKey<'_> {
    (site.offset(), site.source_callee())
}

pub(super) enum Boundary {
    Callback(usize),
    Begin,
    Unanalyzable,
    Other,
}

pub(super) fn resolve_boundary<H: TransactionRuleHost>(
    ctx: &Context<'_, H>,
    file: &Path,
    api: Api<'_>,
) -> Boundary {
    if let Some(&index) = ctx.targets.transactions.get(&api) {
        return Boundary::Callback(index);
    }
    if ctx.targets.begins.contains(&api) {
        return Boundary::Begin;
    }
    let callback = follow(ctx, file, api, |module, export| {
        ctx.targets.transactions.contains_key(&(module, export))
    });
    if let ResolvedApi::Target(module, export) = &callback {
        return Boundary::Callback(ctx.targets.transactions[&(module.as_str(), export.as_str())]);
    }
    let begin = follow(ctx, file, api, |module, export| {
        ctx.targets.begins.contains(&(module, export))
    });
    match (callback, begin) {
        (_, ResolvedApi::Target(_, _)) => Boundary::Begin,
        (ResolvedApi::Unanalyzable, _) | (_, ResolvedApi::Unanalyzable) => Boundary::Unanalyzable,
        _ => Boundary::Other,
    }
}

fn follow<H: TransactionRuleHost>(
    ctx: &Context<'_, H>,
    file: &Path,
    api: Api<'_>,
    is_target: impl Fn(&str, &str) -> bool,
) -> ResolvedApi {
    reexports::follow_export(ctx, file, api.0, api.1, &is_target)
}
