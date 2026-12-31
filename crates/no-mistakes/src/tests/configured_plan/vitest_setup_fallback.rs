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
pub(super) mod scope;
pub(super) use apply::apply_selection;
pub(super) use diagnostics::framework_warnings;
#[cfg(any(test, feature = "test-support"))]
pub use diagnostics::warnings;
pub use diagnostics::warnings_for_framework;
use scope::{
    config_path, deleted_transitive_trigger_paths, is_unsafe, owner_is_known, owner_tests,
    project_name, resolved_config_trigger_paths, trigger_paths,
};

#[derive(Debug)]
pub struct SetupFallback {
    pub reason: String,
    additional_candidates: usize,
    pub picked: Vec<SelectedTest>,
    pub diagnostics: Vec<Warning>,
}

/// Select a conservative, project-bounded fallback only after an unsafe setup
/// declaration is relevant to this change. `used` is applied before the global
/// plan limit so ordinary candidates retain their established priority.
#[cfg(any(test, feature = "test-support"))]
pub fn selection(
    root: &Path,
    changed_files: &[PathBuf],
    deleted_files: &[PathBuf],
    projects: Option<&[ConfigProject]>,
    discovered: &DiscoveredTests,
    used: &HashSet<String>,
    limit: usize,
) -> Option<SetupFallback> {
    selection_for_framework(
        TestFramework::Vitest,
        root,
        (changed_files, deleted_files),
        projects,
        discovered,
        used,
        limit,
    )
}

pub fn selection_for_framework(
    framework: TestFramework,
    root: &Path,
    (changed_files, deleted_files): (&[PathBuf], &[PathBuf]),
    projects: Option<&[ConfigProject]>,
    discovered: &DiscoveredTests,
    used: &HashSet<String>,
    limit: usize,
) -> Option<SetupFallback> {
    select_with_budget(
        framework,
        root,
        (changed_files, deleted_files),
        projects,
        discovered,
        used,
        (limit, &HashSet::new()),
    )
}

fn select_with_budget(
    framework: TestFramework,
    root: &Path,
    (changed_files, deleted_files): (&[PathBuf], &[PathBuf]),
    projects: Option<&[ConfigProject]>,
    discovered: &DiscoveredTests,
    used: &HashSet<String>,
    (limit, counted): (usize, &HashSet<String>),
) -> Option<SetupFallback> {
    let projects = projects?;
    let (label, runner_name) = diagnostics::runner(framework);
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
            // A resolved Playwright setup and its config already have resource edges.
            if framework == TestFramework::Playwright && !unsafe_setup {
                continue;
            }
            let (triggers, resolved_config, deleted_resolved) = if unsafe_setup {
                (
                    trigger_paths(
                        framework,
                        root,
                        project,
                        setup,
                        changed_files,
                        deleted_files,
                    ),
                    false,
                    false,
                )
            } else {
                let config = resolved_config_trigger_paths(setup, changed_files, deleted_files);
                let deleted = deleted_transitive_trigger_paths(setup, deleted_files);
                let (c, d) = (!config.is_empty(), !deleted.is_empty());
                (config.into_iter().chain(deleted).collect(), c, d)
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
            let owner_tests = owner_tests(root, project, discovered, runner_name, setup.field);
            let owner_known = owner_is_known(project);
            let fallback_tests = if owner_known {
                &owner_tests
            } else {
                &discovered.tests
            };
            let mut added_candidate = false;
            selected_owner |= owner_known;
            selected_framework |= !owner_known;
            let reason_label = format!("{label} setup fallback");
            for trigger in triggers {
                for candidate in
                    selected_from_paths(root, fallback_tests, &reason_label, Some(&trigger))
                {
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
                diagnostics.push(diagnostics::fallback_warning(framework, root, setup));
            }
        }
    }

    if !triggered {
        return None;
    }
    let scope = match (selected_owner, selected_framework) {
        (true, false) => "selected owning project tests".to_string(),
        (false, true) => format!("selected discovered {label} tests"),
        (true, true) => format!("selected owning project and discovered {label} tests"),
        (false, false) => unreachable!("a relevant setup fallback has an owner decision"),
    };
    let reason = match (unresolved_triggered, deleted_resolved_triggered, resolved_config_triggered) {
        (false, false, true) => format!("{label} setup configuration changed; {scope}"),
        (true, false, false) => format!("{label} setup dependencies could not be resolved statically; {scope}"),
        (false, true, false) => format!("A transitive dependency of a resolved setup was deleted; {scope}"),
        (true, true, false) => format!("{label} setup dependencies could not be resolved statically and a transitive dependency of a resolved setup was deleted; {scope}"),
        (true, false, true) => format!("{label} setup dependencies could not be resolved statically and setup configuration changed; {scope}"),
        (false, true, true) => format!("A transitive dependency of a resolved setup was deleted and setup configuration changed; {scope}"),
        (true, true, true) => format!("{label} setup dependencies could not be resolved statically, a transitive dependency of a resolved setup was deleted, and setup configuration changed; {scope}"),
        (false, false, false) => unreachable!("a relevant setup fallback has a trigger type"),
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
