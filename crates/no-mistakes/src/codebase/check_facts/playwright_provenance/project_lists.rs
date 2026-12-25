use super::{
    is_indexable, CheckFactPlan, CheckFileFacts, FactRequest, FxHashMap, FxHashSet, ImportRef,
    Path, PathBuf, PathSet, SourceStore,
};
use crate::codebase::testing_analysis::reliability::{ImportedLocation, Location};
use crate::codebase::ts_resolver::ImportResolution;
use no_mistakes_rules_testing::test_reliability::{Position, Shape};
use std::sync::Arc;

mod lookup;

pub(super) type ExportKey = (PathBuf, Arc<str>);

pub(super) fn resolve(
    session: FactRequest<'_>,
    root: &Path,
    sources: &SourceStore,
    plan: &CheckFactPlan,
    resolver: &dyn ImportResolution,
    visible: &PathSet,
    configs: &[PathBuf],
    facts: &mut crate::codebase::ts_source::FileIdMap<CheckFileFacts>,
    support: &mut FxHashMap<PathBuf, CheckFileFacts>,
) {
    let mut wave = initial_wave(configs, facts, visible);
    if wave.is_empty() {
        return;
    }
    let support_plan = CheckFactPlan {
        test_reliability_project_lists: true,
        playwright_fixture_support: plan.playwright_fixture_support,
        postgres_importer_evidence: plan.needs_sql_importers(),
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
                    session,
                    root,
                    &missing,
                    &support_plan,
                    None,
                    sources,
                ),
            );
        }
        let mut next = Vec::new();
        for item in wave {
            if !visited.insert(item.clone()) {
                continue;
            }
            let (file, name, vitest) = item;
            let Some(file_facts) = support
                .get(&file)
                .or_else(|| facts.get(&file))
                .filter(|f| f.parse_error.is_none() && f.parsed)
            else {
                continue;
            };
            lookup::enqueue_next(
                resolver, visible, &file, &name, vitest, file_facts, &mut next,
            );
        }
        wave = next;
    }
    apply_updates(configs, facts, support, resolver, visible);
}

fn initial_wave(
    configs: &[PathBuf],
    facts: &crate::codebase::ts_source::FileIdMap<CheckFileFacts>,
    visible: &PathSet,
) -> Vec<(PathBuf, Arc<str>, bool)> {
    let mut wave = Vec::new();
    for path in configs {
        let Some(file) = facts.get(path) else {
            continue;
        };
        for location in &file.test_reliability {
            if let Some(target) = imported_list_target(location, visible) {
                wave.push(target);
            }
        }
    }
    wave
}

fn apply_updates(
    configs: &[PathBuf],
    facts: &mut crate::codebase::ts_source::FileIdMap<CheckFileFacts>,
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
            let Some((target, name, vitest)) = imported_list_target(location, visible) else {
                continue;
            };
            let mut visiting = FxHashSet::default();
            if let lookup::Lookup::Found(entries) = lookup::resolve_export(
                resolver,
                visible,
                facts,
                support,
                &(target, name),
                vitest,
                &mut visiting,
            ) {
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

fn imported_list_target(
    location: &Location,
    visible: &PathSet,
) -> Option<(PathBuf, Arc<str>, bool)> {
    let Shape::UnreadRetry(target, Position::Projects) = location.shape else {
        return None;
    };
    let settings = location.settings_import.as_ref()?;
    if settings.called || !settings.members.is_empty() {
        return None;
    }
    let module = settings.module.as_ref()?;
    is_repo_module(visible, module).then(|| {
        (
            module.clone(),
            Arc::clone(&settings.import.name),
            target == "Vitest test.retry",
        )
    })
}

pub(super) fn nested_target(
    resolver: &dyn ImportResolution,
    visible: &PathSet,
    from: &Path,
    location: &Location,
) -> Option<ExportKey> {
    if !matches!(location.shape, Shape::UnreadRetry(_, Position::Projects)) {
        return None;
    }
    let settings = location.settings_import.as_ref()?;
    if settings.called || !settings.members.is_empty() {
        return None;
    }
    resolve_repo_key(resolver, visible, from, &settings.import)
}

pub(super) fn resolve_repo_key(
    resolver: &dyn ImportResolution,
    visible: &PathSet,
    from: &Path,
    import: &ImportRef,
) -> Option<ExportKey> {
    let file = resolver.resolve(&import.specifier, from)?;
    is_repo_module(visible, &file).then(|| (file, Arc::clone(&import.name)))
}

fn is_repo_module(visible: &PathSet, path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let declaration =
        name.ends_with(".d.ts") || name.ends_with(".d.mts") || name.ends_with(".d.cts");
    visible.contains(path) && is_indexable(path) && !declaration
}
