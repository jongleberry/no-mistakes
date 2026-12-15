//! Conservative impact handling for Vitest setup declarations that cannot be
//! resolved statically. These declarations deliberately stay out of the
//! ordinary dependency graph, but must not produce a confidently empty plan.

use crate::integration_tests::types::{ConfigProject, VitestSetupDependency};
use crate::tests::configured_plan_candidates::{merge_selected, selected_from_paths, stable_take};
use crate::tests::plan::relative_path;
use crate::tests::{SelectedTest, TestFramework, TestPlanGroupResult, Warning};
use no_mistakes::codebase::test_discovery::DiscoveredTests;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

mod apply;
mod diagnostics;
mod scope;
pub(super) use apply::apply_selection;
pub(super) use diagnostics::framework_warnings;
pub(crate) use diagnostics::warnings;
use scope::{
    config_path, deleted_transitive_trigger_paths, is_unsafe, owner_is_known, owner_tests,
    project_name, resolved_config_trigger_paths, trigger_paths,
};

#[derive(Debug)]
pub(crate) struct SetupFallback {
    pub(crate) reason: String,
    additional_candidates: usize,
    pub(crate) picked: Vec<SelectedTest>,
    pub(crate) diagnostics: Vec<Warning>,
}

/// Select a conservative, project-bounded fallback only after an unsafe setup
/// declaration is relevant to this change. `used` is applied before the global
/// plan limit so ordinary candidates retain their established priority.
pub(crate) fn selection(
    root: &Path,
    changed_files: &[PathBuf],
    deleted_files: &[PathBuf],
    projects: Option<&[ConfigProject]>,
    discovered: &DiscoveredTests,
    used: &HashSet<String>,
    limit: usize,
) -> Option<SetupFallback> {
    select_with_budget(
        root,
        changed_files,
        deleted_files,
        projects,
        discovered,
        used,
        (limit, &HashSet::new()),
    )
}

fn select_with_budget(
    root: &Path,
    changed_files: &[PathBuf],
    deleted_files: &[PathBuf],
    projects: Option<&[ConfigProject]>,
    discovered: &DiscoveredTests,
    used: &HashSet<String>,
    (limit, counted): (usize, &HashSet<String>),
) -> Option<SetupFallback> {
    let projects = projects?;
    let mut candidates = BTreeMap::new();
    let mut selected_owner = false;
    let mut selected_framework = false;
    let mut triggered = false;
    let mut unresolved_triggered = false;
    let mut diagnostics = Vec::new();
    let mut deleted_resolved_triggered = false;
    let mut resolved_config_triggered = false;

    for project in projects {
        for setup in &project.vitest_setup {
            let unsafe_setup = is_unsafe(setup);
            let (triggers, resolved_config, deleted_resolved) = if unsafe_setup {
                (
                    trigger_paths(root, project, setup, changed_files, deleted_files),
                    false,
                    false,
                )
            } else {
                let config = resolved_config_trigger_paths(setup, changed_files, deleted_files);
                let deleted = deleted_transitive_trigger_paths(setup, deleted_files);
                let config_triggered = !config.is_empty();
                let deleted_triggered = !deleted.is_empty();
                (
                    config.into_iter().chain(deleted).collect(),
                    config_triggered,
                    deleted_triggered,
                )
            };
            if triggers.is_empty() {
                continue;
            }
            triggered = true;
            if unsafe_setup {
                unresolved_triggered = true;
            } else {
                deleted_resolved_triggered |= deleted_resolved;
            }
            resolved_config_triggered |= resolved_config;
            let owner_tests = owner_tests(root, project, discovered);
            // An owner is established by the parsed project identity, not by
            // whether that owner happens to have an eligible test in this
            // environment. Reclassifying an empty, known owner as framework
            // wide would let a disabled/excluded project select unrelated
            // tests.
            let owner_known = owner_is_known(project);
            let fallback_tests = if owner_known {
                &owner_tests
            } else {
                &discovered.tests
            };
            let mut added_candidate = false;
            selected_owner |= owner_known;
            selected_framework |= !owner_known;
            for trigger in triggers {
                for candidate in selected_from_paths(
                    root,
                    fallback_tests,
                    "Vitest setup fallback",
                    Some(&trigger),
                ) {
                    if used.contains(&candidate.test_file) {
                        continue;
                    }
                    added_candidate = true;
                    candidates
                        .entry(candidate.test_file.clone())
                        .and_modify(|existing| merge_selected(existing, &candidate))
                        .or_insert(candidate);
                }
            }
            if unsafe_setup && added_candidate {
                diagnostics.push(diagnostics::fallback_warning(root, setup));
            }
        }
    }

    if !triggered {
        return None;
    }
    let scope = match (selected_owner, selected_framework) {
        (true, false) => "selected owning project tests",
        (false, true) => "selected discovered Vitest tests",
        (true, true) => "selected owning project and discovered Vitest tests",
        (false, false) => unreachable!("a relevant Vitest setup fallback has an owner decision"),
    };
    let reason = match (
        unresolved_triggered,
        deleted_resolved_triggered,
        resolved_config_triggered,
    ) {
        (false, false, true) => format!("Vitest setup configuration changed; {scope}"),
        (true, false, false) => {
            format!("Vitest setup dependencies could not be resolved statically; {scope}")
        }
        (false, true, false) => {
            format!("A transitive dependency of a resolved setup was deleted; {scope}")
        }
        (true, true, false) => format!(
            "Vitest setup dependencies could not be resolved statically and a transitive dependency of a resolved setup was deleted; {scope}"
        ),
        (true, false, true) => format!(
            "Vitest setup dependencies could not be resolved statically and setup configuration changed; {scope}"
        ),
        (false, true, true) => format!(
            "A transitive dependency of a resolved setup was deleted and setup configuration changed; {scope}"
        ),
        (true, true, true) => format!(
            "Vitest setup dependencies could not be resolved statically, a transitive dependency of a resolved setup was deleted, and setup configuration changed; {scope}"
        ),
        (false, false, false) => unreachable!("a relevant Vitest setup fallback has a trigger type"),
    };
    diagnostics.sort_by(|a, b| (&a.file, a.line, &a.message).cmp(&(&b.file, b.line, &b.message)));
    diagnostics.dedup();
    Some(SetupFallback {
        reason,
        additional_candidates: candidates
            .keys()
            .filter(|file| !counted.contains(*file))
            .count(),
        picked: stable_take(candidates.into_values().collect(), limit),
        diagnostics,
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
