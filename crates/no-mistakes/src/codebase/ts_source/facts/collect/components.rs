use super::{collect_file_facts_with_sources_and_session, TsFactContext, TsFactMap, TsFactPlan};
use crate::codebase::{
    analysis_session::AnalysisSession,
    dependencies::graph::TsFactLookup,
    ts_resolver::{normalize_path, ImportResolution},
    ts_source::SourceStore,
};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use swc_next_markup_parser::Dialect;

mod mdx;
mod script;
pub(crate) use script::script;

pub(crate) fn is_mdx(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()) == Some("mdx")
}

pub(crate) fn is_component(path: &Path) -> bool {
    dialect(path).is_some() || is_mdx(path)
}

fn dialect(path: &Path) -> Option<Dialect> {
    match path.extension()?.to_str()? {
        "vue" => Some(Dialect::Vue),
        "astro" => Some(Dialect::Astro),
        "svelte" => Some(Dialect::Svelte),
        _ => None,
    }
}

// Expand component imports (relative and tsconfig path aliases) that are not
// yet present in `lookup`, returning only the newly collected component facts.
pub(crate) fn expand_missing_with_resolver(
    seed_paths: &[PathBuf],
    lookup: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    session: &AnalysisSession,
    plan: TsFactPlan,
    context: &TsFactContext,
    sources: &SourceStore,
) -> TsFactMap {
    let mut extra = TsFactMap::from_iter_with_plan_and_inventory(
        std::iter::empty(),
        plan,
        std::sync::Arc::clone(sources.inventory()),
    );
    if !plan.needs_import_facts() && !plan.symbols {
        return extra;
    }
    if !sources
        .inventory()
        .paths()
        .iter()
        .any(|path| is_component(path))
    {
        return extra;
    }
    let mut seen = HashSet::new();
    let mut pending = Vec::new();
    let enqueue = |path: &Path, file: &super::super::TsFileFacts, pending: &mut Vec<PathBuf>| {
        for import in &file.imports {
            let spec = &import.specifier;
            if !spec.starts_with('.')
                && !spec.starts_with('/')
                && !resolver.matches_paths_alias(spec, path)
            {
                continue;
            }
            if let Some(target) = resolver.resolve(spec, path) {
                let target = normalize_path(&target);
                if is_component(&target) {
                    pending.push(target);
                }
            }
        }
    };
    for path in sources.inventory().paths().iter() {
        if is_mdx(path) {
            pending.push(path.clone());
        }
    }
    for path in seed_paths {
        if seen.insert(path.clone()) {
            if let Some(file) = lookup.get_ts_facts(path) {
                enqueue(path, file, &mut pending);
            }
        }
    }
    while let Some(path) = pending.pop() {
        if !seen.insert(path.clone()) || sources.inventory().id_for_path(&path).is_none() {
            continue;
        }
        if let Some(existing) = lookup.get_ts_facts(&path) {
            enqueue(&path, existing, &mut pending);
            continue;
        }
        if crate::invocation::check_timeout().is_err() {
            break;
        }
        session.record_work("ts_facts.files", 1);
        if let Some(file) = collect_file_facts_with_sources_and_session(
            session, &path, plan, context, sources, false,
        ) {
            enqueue(&path, &file, &mut pending);
            extra.insert(path, file);
        }
    }
    extra
}

// Follow only imports of discovered files. Inserting before expanding the next
// frontier also bounds cycles and diamonds to one collection per component.
pub(super) fn expand(
    mut facts: TsFactMap,
    session: &AnalysisSession,
    plan: TsFactPlan,
    context: &TsFactContext,
    sources: &SourceStore,
) -> TsFactMap {
    if !plan.needs_import_facts() && !plan.symbols {
        return facts;
    }
    let mut pending = Vec::new();
    let enqueue = |path: &Path, file: &super::super::TsFileFacts, pending: &mut Vec<_>| {
        for import in &file.imports {
            let spec = Path::new(&import.specifier);
            if is_component(spec) && (spec.starts_with(".") || spec.starts_with("..")) {
                if let Some(parent) = path.parent() {
                    pending.push(normalize_path(&parent.join(spec)));
                }
            }
        }
    };
    for path in sources.inventory().paths().iter() {
        if is_mdx(path) {
            pending.push(path.clone());
        }
    }
    for (path, file) in facts.iter() {
        enqueue(path, file, &mut pending);
    }
    while let Some(path) = pending.pop() {
        if facts.contains_key(&path) || sources.inventory().id_for_path(&path).is_none() {
            continue;
        }
        if crate::invocation::check_timeout().is_err() {
            break;
        }
        session.record_work("ts_facts.files", 1);
        if let Some(file) = collect_file_facts_with_sources_and_session(
            session, &path, plan, context, sources, false,
        ) {
            enqueue(&path, &file, &mut pending);
            facts.insert(path, file);
        }
    }
    facts
}
