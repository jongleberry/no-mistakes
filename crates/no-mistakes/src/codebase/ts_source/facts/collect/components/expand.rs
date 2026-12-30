mod seeds;

use super::{
    is_component, is_component_specifier, is_mdx, workspace_gap_message, ComponentExpansion,
    ExpandMissingRequest,
};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_resolver::{normalize_path, ImportResolution, WorkspaceFallbackResolver};
use crate::codebase::ts_source::facts::{
    collect::collect_file_facts_with_sources_and_session, TsFactContext, TsFactMap, TsFactPlan,
    TsFileFacts,
};
use crate::codebase::ts_source::SourceStore;
use rayon::prelude::*;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

fn covers_demand(file: &TsFileFacts, plan: TsFactPlan, lookup_covers_plan: bool) -> bool {
    lookup_covers_plan
        && (!plan.function_calls || file.function_calls.is_present())
        && (!plan.symbol_references || file.symbol_references.is_present())
}

fn collect_frontier(
    batch: Vec<PathBuf>,
    session: &AnalysisSession,
    plan: TsFactPlan,
    context: &TsFactContext,
    sources: &SourceStore,
) -> Vec<(PathBuf, TsFileFacts)> {
    session.record_work("ts_facts.files", batch.len() as u64);
    let observer = crate::diagnostics::current();
    let mut collected: Vec<_> = batch
        .into_par_iter()
        .filter_map(|path| {
            crate::diagnostics::with_observer(observer.clone(), || {
                crate::invocation::check_timeout().ok().and_then(|()| {
                    collect_file_facts_with_sources_and_session(
                        session, &path, plan, context, sources, false,
                    )
                    .map(|file| (path, file))
                })
            })
        })
        .collect();
    collected.sort_by(|a, b| a.0.cmp(&b.0));
    collected
}

// Expand component imports (relative, tsconfig path aliases, and workspace
// package names) not yet in `lookup`, and collect components again when their
// existing facts do not cover the requested `plan`. Returns newly collected
// component facts and any unresolved workspace component gaps.
pub(crate) fn expand_missing_with_resolver(req: ExpandMissingRequest<'_>) -> ComponentExpansion {
    let (seed_paths, lookup, resolver) = (req.seed_paths, req.lookup, req.resolver);
    let (workspace, visible, session) = (req.workspace, req.visible, req.session);
    let (plan, context, sources) = (req.plan, req.context, req.sources);
    let inv = sources.inventory();
    let mut extra = TsFactMap::from_iter_with_plan_and_inventory([], plan, inv.clone());
    let mut gaps = Vec::new();
    let has_components = inv.paths().iter().any(|p| is_component(p));
    if (!plan.needs_import_facts() && !plan.symbols)
        || (!has_components && !workspace.has_resolvable_packages())
    {
        return ComponentExpansion { extra, gaps };
    }
    let lookup_covers_plan = lookup.covers_ts_fact_plan(plan);
    let pkg_resolver = WorkspaceFallbackResolver::new(resolver, workspace, visible);
    let mut seen = HashSet::new();
    let mut frontier = Vec::new();
    let enqueue = |path: &Path, file: &TsFileFacts, next: &mut Vec<PathBuf>, gaps: &mut Vec<_>| {
        for import in &file.imports {
            let spec = &import.specifier;
            let is_workspace = workspace.recognizes_specifier_from(spec, path);
            if !has_components && !is_workspace {
                continue;
            }
            if !is_workspace
                && !spec.starts_with('.')
                && !spec.starts_with('/')
                && !resolver.matches_paths_alias(spec, path)
            {
                continue;
            }
            if let Some(target) = pkg_resolver.resolve_for_load(spec, path, import.kind) {
                let target = normalize_path(&target);
                if is_component(&target) {
                    if inv.id_for_path(&target).is_some() {
                        next.push(target);
                    } else if is_workspace {
                        gaps.push((path.to_path_buf(), workspace_gap_message(spec)));
                    }
                }
            } else if is_workspace
                && (is_component_specifier(spec)
                    || pkg_resolver
                        .resolution_candidates_for_load(spec, path, import.kind)
                        .iter()
                        .any(|candidate| is_component(candidate)))
            {
                gaps.push((path.to_path_buf(), workspace_gap_message(spec)));
            }
        }
    };
    if has_components {
        for path in inv.paths().iter() {
            if is_mdx(path)
                || (is_component(path)
                    && lookup
                        .get_ts_facts(path)
                        .is_some_and(|f| !covers_demand(f, plan, lookup_covers_plan)))
            {
                frontier.push(path.clone());
            }
        }
    }
    // Keep first-seen order for imports that contribute competing gap messages.
    let seeds: Vec<_> = seed_paths
        .iter()
        .filter(|path| seen.insert((*path).clone()))
        .collect();
    crate::perf_trace::trace("components.seed_imports", || {
        seeds::scan(&seeds, lookup, enqueue, &mut frontier, &mut gaps);
    });
    while !frontier.is_empty() && crate::invocation::check_timeout().is_ok() {
        let mut batch = Vec::new();
        let mut next = Vec::new();
        for path in std::mem::take(&mut frontier) {
            if !seen.insert(path.clone()) || inv.id_for_path(&path).is_none() {
                continue;
            }
            if let Some(existing) = lookup
                .get_ts_facts(&path)
                .filter(|file| covers_demand(file, plan, lookup_covers_plan))
            {
                enqueue(&path, existing, &mut next, &mut gaps);
            } else {
                batch.push(path);
            }
        }
        if !batch.is_empty() {
            for (path, file) in collect_frontier(batch, session, plan, context, sources) {
                enqueue(&path, &file, &mut next, &mut gaps);
                extra.insert(path, file);
            }
        }
        frontier = next;
    }
    ComponentExpansion { extra, gaps }
}

// Seed every `.mdx` file in the inventory and follow relative component imports
// of discovered files; deduplicating each frontier bounds cycles and diamonds.
pub(crate) fn expand(
    mut facts: TsFactMap,
    session: &AnalysisSession,
    plan: TsFactPlan,
    context: &TsFactContext,
    sources: &SourceStore,
) -> TsFactMap {
    if !plan.needs_import_facts() && !plan.symbols {
        return facts;
    }
    let mut seen: HashSet<PathBuf> = facts.iter().map(|(p, _)| p.clone()).collect();
    let mut frontier = Vec::new();
    let enqueue = |path: &Path, file: &TsFileFacts, next: &mut Vec<PathBuf>| {
        for import in &file.imports {
            let spec = Path::new(&import.specifier);
            if is_component(spec) && (spec.starts_with(".") || spec.starts_with("..")) {
                if let Some(parent) = path.parent() {
                    next.push(normalize_path(&parent.join(spec)));
                }
            }
        }
    };
    for path in sources.inventory().paths().iter() {
        if is_mdx(path) {
            frontier.push(path.clone());
        }
    }
    for (path, file) in facts.iter() {
        enqueue(path, file, &mut frontier);
    }
    while !frontier.is_empty() && crate::invocation::check_timeout().is_ok() {
        let batch: Vec<_> = std::mem::take(&mut frontier)
            .into_iter()
            .filter(|path| {
                seen.insert(path.clone()) && sources.inventory().id_for_path(path).is_some()
            })
            .collect();
        if batch.is_empty() {
            continue;
        }
        for (path, file) in collect_frontier(batch, session, plan, context, sources) {
            enqueue(&path, &file, &mut frontier);
            facts.insert(path, file);
        }
    }
    facts
}
