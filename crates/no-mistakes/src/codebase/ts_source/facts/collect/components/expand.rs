use super::{is_component, is_component_specifier, is_mdx};
use crate::codebase::{
    analysis_session::AnalysisSession,
    dependencies::graph::TsFactLookup,
    ts_resolver::{normalize_path, ImportResolution, VisiblePathLookup, WorkspaceFallbackResolver},
    ts_source::{
        facts::{collect::collect_file_facts_with_sources_and_session, TsFactContext, TsFactMap, TsFactPlan, TsFileFacts},
        SourceStore,
    },
    workspace_resolution::IndexedWorkspaceMap,
};
use rayon::prelude::*;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(crate) struct ComponentExpansion {
    pub(crate) extra: TsFactMap,
    pub(crate) gaps: Vec<(PathBuf, String)>,
}

pub(crate) fn record_expansion_gaps(facts: &mut TsFactMap, gaps: Vec<(PathBuf, String)>) {
    for (path, message) in gaps {
        if let Some(file_facts) = facts.get_mut(&path) {
            file_facts.component_resource_gap.get_or_insert(message);
        }
    }
}

fn workspace_gap_message(spec: &str) -> String {
    format!("workspace component import could not be resolved inside the repository: {spec}")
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
// package names) that are not yet present in `lookup`, returning the newly
// collected component facts and any unresolved workspace component gaps.
#[allow(clippy::too_many_arguments)]
pub(crate) fn expand_missing_with_resolver(
    seed_paths: &[PathBuf],
    lookup: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    workspace: &IndexedWorkspaceMap,
    visible: &dyn VisiblePathLookup,
    session: &AnalysisSession,
    plan: TsFactPlan,
    context: &TsFactContext,
    sources: &SourceStore,
) -> ComponentExpansion {
    let mut extra = TsFactMap::from_iter_with_plan_and_inventory(
        std::iter::empty(),
        plan,
        std::sync::Arc::clone(sources.inventory()),
    );
    let mut gaps = Vec::new();
    if (!plan.needs_import_facts() && !plan.symbols)
        || (!sources.inventory().paths().iter().any(|p| is_component(p))
            && !workspace.has_resolvable_packages())
    {
        return ComponentExpansion { extra, gaps };
    }
    let pkg_resolver = WorkspaceFallbackResolver::new(resolver, workspace, visible);
    let mut seen = HashSet::new();
    let mut frontier = Vec::new();
    let enqueue = |path: &Path, file: &TsFileFacts, next: &mut Vec<PathBuf>, gaps: &mut Vec<_>| {
        for import in &file.imports {
            let spec = &import.specifier;
            let is_workspace = workspace.recognizes_specifier_from(spec, path);
            if !spec.starts_with('.')
                && !spec.starts_with('/')
                && !resolver.matches_paths_alias(spec, path)
                && !is_workspace
            {
                continue;
            }
            if let Some(target) = pkg_resolver.resolve(spec, path) {
                let target = normalize_path(&target);
                if is_component(&target) {
                    if sources.inventory().id_for_path(&target).is_some() {
                        next.push(target);
                    } else if is_workspace {
                        gaps.push((path.to_path_buf(), workspace_gap_message(spec)));
                    }
                }
            } else if is_workspace
                && (is_component_specifier(spec)
                    || pkg_resolver
                        .resolution_candidates(spec, path)
                        .iter()
                        .any(|candidate| is_component(candidate)))
            {
                gaps.push((path.to_path_buf(), workspace_gap_message(spec)));
            }
        }
    };
    for path in sources.inventory().paths().iter().filter(|p| is_mdx(p)) {
        frontier.push(path.clone());
    }
    for path in seed_paths {
        if seen.insert(path.clone()) {
            if let Some(file) = lookup.get_ts_facts(path) {
                enqueue(path, file, &mut frontier, &mut gaps);
            }
        }
    }
    while !frontier.is_empty() && crate::invocation::check_timeout().is_ok() {
        let mut batch = Vec::new();
        let mut next = Vec::new();
        for path in std::mem::take(&mut frontier) {
            if !seen.insert(path.clone()) || sources.inventory().id_for_path(&path).is_none() {
                continue;
            }
            if let Some(existing) = lookup.get_ts_facts(&path) {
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

// Follow only imports of discovered files. Deduplicating each frontier bounds
// cycles and diamonds to one collection per component.
pub(crate) fn expand(
    mut facts: TsFactMap,
    session: &AnalysisSession,
    plan: TsFactPlan,
    context: &TsFactContext,
    sources: &SourceStore,
) -> TsFactMap {
    if !plan.needs_import_facts() && !plan.symbols { return facts; }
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
    for path in sources.inventory().paths().iter().filter(|p| is_mdx(p)) {
        frontier.push(path.clone());
    }
    for (path, file) in facts.iter() {
        enqueue(path, file, &mut frontier);
    }
    while !frontier.is_empty() && crate::invocation::check_timeout().is_ok() {
        let batch: Vec<_> = std::mem::take(&mut frontier)
            .into_iter()
            .filter(|path| seen.insert(path.clone()) && sources.inventory().id_for_path(path).is_some())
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
