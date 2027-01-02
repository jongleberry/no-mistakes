//! Warnings and project-scoped fallback for Vitest aliases that could not be read statically.

use super::vitest_setup_fallback::scope::owner_is_known;
use no_mistakes_core::codebase::test_discovery::DiscoveredTests;
use no_mistakes_core::codebase::test_filter::TestFileFilter;
use no_mistakes_core::integration_tests::types::ConfigProject;
use no_mistakes_core::tests::plan::relative_path;
use no_mistakes_core::tests::{
    warning_key, Confidence, ImpactReason, SelectedTest, Warning, WarningKey,
};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

mod scope;
mod vite_module_extensions;
pub(crate) use scope::{apply_configured, is_vite_aliasable_module, ConfiguredSelection};

pub(crate) struct AliasFallback {
    pub(crate) reason: String,
    pub(crate) candidates: Vec<SelectedTest>,
}

pub(crate) fn warnings(root: &Path, projects: Option<&[ConfigProject]>) -> Vec<Warning> {
    let mut grouped: BTreeMap<(String, &'static str), BTreeSet<(u32, u32)>> = BTreeMap::new();
    for unread in projects
        .unwrap_or_default()
        .iter()
        .flat_map(|project| &project.unread_vitest_aliases)
    {
        grouped
            .entry((relative_path(root, &unread.path), unread.field))
            .or_default()
            .insert((unread.line, unread.offset));
    }
    grouped
        .into_iter()
        .map(|((file, field), sites)| {
            let first_line = sites.first().map(|(line, _)| *line).unwrap_or(1);
            let count = sites.len();
            let noun = if count == 1 { "entry" } else { "entries" };
            Warning {
                r#type: crate::unresolved_config::WARNING_TYPE.into(),
                file,
                line: Some(first_line),
                message: format!(
                    "Cannot resolve {count} Vitest `{field}` {noun} statically. Use a plain object or array of `{{ find, replacement }}` entries with fixed string keys, const or imported spreads, `Object.entries(map).map(([find, replacement]) => ({{ find, replacement }}))`, and static string, `path.resolve`, or `fileURLToPath(new URL(...))` replacements."
                ),
            }
        })
        .collect()
}

use crate::configured_plan_candidates::merge_selected;

pub(crate) fn selection<'a>(
    root: &Path,
    changed_files: &[PathBuf],
    deleted_files: &[PathBuf],
    projects: Option<&[ConfigProject]>,
    discovered: &DiscoveredTests,
    test_filter: Option<&TestFileFilter>,
    selected_tests: impl Iterator<Item = &'a SelectedTest>,
) -> Option<AliasFallback> {
    let unread_projects: Vec<&ConfigProject> = projects?
        .iter()
        .filter(|project| !project.unread_vitest_aliases.is_empty())
        .collect();
    if unread_projects.is_empty() {
        return None;
    }
    let mut reached_normally = HashSet::new();
    for test in selected_tests {
        reached_normally.insert(test.test_file.clone());
        for reason in &test.reasons {
            let file = reason
                .changed_file
                .split_once('#')
                .map_or(reason.changed_file.as_str(), |(file, _)| file);
            reached_normally.insert(file.to_string());
        }
    }
    let unreached: Vec<String> = changed_files
        .iter()
        .chain(deleted_files)
        .filter(|path| is_vite_aliasable_module(path))
        .map(|path| relative_path(root, path))
        .filter(|rel| {
            !reached_normally.contains(rel)
                && !test_filter.is_some_and(|filter| filter.is_match_rel(rel))
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if unreached.is_empty() {
        return None;
    }
    let mut candidates: BTreeMap<String, SelectedTest> = BTreeMap::new();
    let mut selected_owner = false;
    let mut selected_framework = false;
    for project in unread_projects {
        let owner_known = owner_is_known(project);
        let owned = scope::owned_tests(root, project, discovered, owner_known);
        if owned.is_empty() {
            continue;
        }
        selected_owner |= owner_known;
        selected_framework |= !owner_known;
        for (test_path, targets) in owned {
            let test_file = relative_path(root, test_path);
            let reasons = unreached
                .iter()
                .map(|changed| {
                    ImpactReason::new(
                        changed.clone(),
                        vec![changed.clone(), test_file.clone()],
                        vec!["possible-vitest-alias".into()],
                        vec![None],
                    )
                })
                .collect();
            let candidate = SelectedTest {
                kind: None,
                native_scope: Default::default(),
                test_file: test_file.clone(),
                confidence: Confidence::Low,
                reasons,
                targets,
            };
            candidates
                .entry(test_file)
                .and_modify(|existing| merge_selected(existing, &candidate))
                .or_insert(candidate);
        }
    }
    if candidates.is_empty() {
        return None;
    }
    let scope = match (selected_owner, selected_framework) {
        (true, false) => "selected owning project tests",
        (false, true) => "selected discovered Vitest tests",
        _ => "selected owning project and discovered Vitest tests",
    };
    Some(AliasFallback {
        reason: format!("Vitest aliases could not be read statically; {scope}"),
        candidates: candidates.into_values().collect(),
    })
}

pub(crate) fn apply_union(
    root: &Path,
    (changed_files, deleted_files): (&[PathBuf], &[PathBuf]),
    projects: &[ConfigProject],
    (discovered, test_filter): (&DiscoveredTests, Option<&TestFileFilter>),
    selected_map: &mut HashMap<PathBuf, SelectedTest>,
    (warnings_out, warnings_seen): (&mut Vec<Warning>, &mut HashSet<WarningKey>),
    reasons: &mut Vec<String>,
) {
    for warning in warnings(root, Some(projects)) {
        if warnings_seen.insert(warning_key(&warning)) {
            warnings_out.push(warning);
        }
    }
    if let Some(fallback) = selection(
        root,
        changed_files,
        deleted_files,
        Some(projects),
        discovered,
        test_filter,
        selected_map.values(),
    ) {
        for test in fallback.candidates {
            crate::plan::merge_selected_by_test_file(root, selected_map, &test);
        }
        reasons.push(fallback.reason);
    }
}

#[cfg(test)]
mod tests;
