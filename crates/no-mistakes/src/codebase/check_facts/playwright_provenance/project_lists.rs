use super::{
    CheckFactPlan, CheckFileFacts, FactRequest, FxHashMap, FxHashSet, Path, PathBuf, PathSet,
    SourceStore,
};
use crate::codebase::testing_analysis::reliability::ImportedLocation;
use crate::codebase::ts_resolver::ImportResolution;
use crate::codebase::ts_source::FileIdMap;
use std::sync::Arc;

mod lookup;
mod targets;
use targets::{imported_target, nested_target, resolve_repo_key, Kind};

pub(super) type ExportKey = (PathBuf, Arc<str>);

pub(super) struct Context<'a> {
    pub(super) session: FactRequest<'a>,
    pub(super) root: &'a Path,
    pub(super) sources: &'a SourceStore,
    pub(super) plan: &'a CheckFactPlan,
    pub(super) resolver: &'a dyn ImportResolution,
    pub(super) visible: &'a PathSet,
}

pub(super) fn resolve(
    ctx: Context<'_>,
    configs: &[PathBuf],
    facts: &mut FileIdMap<CheckFileFacts>,
    support: &mut FxHashMap<PathBuf, CheckFileFacts>,
) {
    let mut wave = initial_wave(configs, facts, ctx.visible);
    if wave.is_empty() {
        return;
    }
    let support_plan = CheckFactPlan {
        test_reliability_project_lists: true,
        playwright_fixture_support: ctx.plan.playwright_fixture_support,
        postgres_importer_evidence: ctx.plan.needs_sql_importers(),
        ..CheckFactPlan::default()
    };
    let mut attempted = PathSet::default();
    let mut visited = FxHashSet::default();
    while !wave.is_empty() && crate::invocation::check_timeout().is_ok() {
        wave.sort();
        wave.dedup();
        let mut missing: Vec<_> = wave
            .iter()
            .filter(|(file, _, _)| {
                !support.contains_key(file)
                    && facts
                        .get(file)
                        .is_none_or(|f| !f.parsed && f.parse_error.is_none())
                    && attempted.insert(file.clone())
            })
            .map(|(file, _, _)| file.clone())
            .collect();
        missing.sort();
        missing.dedup();
        if !missing.is_empty() {
            support.extend(
                super::super::collect_helpers::collect_fact_entries_with_sources(
                    ctx.session,
                    ctx.root,
                    &missing,
                    &support_plan,
                    None,
                    ctx.sources,
                ),
            );
        }
        let mut next = Vec::new();
        for item in wave {
            if !visited.insert(item.clone()) {
                continue;
            }
            let (file, name, kind) = item;
            let Some(file_facts) = support
                .get(&file)
                .or_else(|| facts.get(&file))
                .filter(|f| f.parse_error.is_none() && f.parsed)
            else {
                continue;
            };
            lookup::enqueue_next(
                ctx.resolver,
                ctx.visible,
                &file,
                &name,
                kind,
                file_facts,
                &mut next,
            );
        }
        wave = next;
    }
    apply_updates(configs, facts, support, ctx.resolver, ctx.visible);
}

fn initial_wave(
    configs: &[PathBuf],
    facts: &FileIdMap<CheckFileFacts>,
    visible: &PathSet,
) -> Vec<(PathBuf, Arc<str>, Kind)> {
    let mut wave = Vec::new();
    for path in configs {
        let Some(file) = facts.get(path) else {
            continue;
        };
        for location in &file.test_reliability {
            if let Some(target) = imported_target(location, visible) {
                wave.push(target);
            }
        }
    }
    wave
}

fn apply_updates(
    configs: &[PathBuf],
    facts: &mut FileIdMap<CheckFileFacts>,
    support: &FxHashMap<PathBuf, CheckFileFacts>,
    resolver: &dyn ImportResolution,
    visible: &PathSet,
) {
    let mut updates: Vec<(PathBuf, usize, Vec<ImportedLocation>)> = Vec::new();
    for path in configs {
        let Some(file) = facts.get(path) else {
            continue;
        };
        for (index, location) in file.test_reliability.iter().enumerate() {
            let Some((target, name, kind)) = imported_target(location, visible) else {
                continue;
            };
            let mut visiting = FxHashSet::default();
            if let lookup::Lookup::Found(mut entries) = lookup::resolve_export(
                resolver,
                visible,
                facts,
                support,
                &(target, name),
                kind,
                &mut visiting,
            ) {
                if let Some(argument) = location
                    .settings_import
                    .as_ref()
                    .and_then(|s| s.argument.as_ref())
                {
                    entries.extend(argument.iter().cloned().map(|location| ImportedLocation {
                        file: path.clone(),
                        location,
                    }));
                }
                updates.push((path.clone(), index, entries));
            }
        }
    }
    for (path, index, entries) in updates {
        if let Some(file) = facts.get_mut(&path) {
            if let Some(location) = file.test_reliability.get_mut(index) {
                location.resolved_projects = Some(entries);
            }
        }
    }
}
