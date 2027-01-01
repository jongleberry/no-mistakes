// Legacy triggers request a framework-wide fallback. Structured triggers select
// named runner projects. The last matching pattern decides inclusion.

use super::TestFramework;
use anyhow::Result;
use globset::{GlobBuilder, GlobMatcher};
use no_mistakes_core::codebase::test_discovery::project_dependency_patterns;
use no_mistakes_core::config::v2::schema::{
    NoMistakesConfig, TestPlanIgnoredChangedTestsFramework, TestPlanProjectDependency,
};
use no_mistakes_core::tests::plan::relative_path;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

#[path = "dep_triggers_named.rs"]
mod dep_triggers_named;
#[path = "dep_triggers_validate.rs"]
pub(crate) mod dep_triggers_validate;

#[derive(Debug, Default)]
pub struct DependencyTriggers {
    pub fallback: Option<(String, PathBuf)>,
    /// Changed files that selected each runner-project name. A `BTree*` shape
    /// makes both selection and rendered reasons deterministic.
    pub targeted: BTreeMap<PathBuf, BTreeSet<String>>,
    /// Changed files that selected explicit discovered test files via `tests`.
    pub targeted_tests: BTreeMap<PathBuf, BTreeSet<PathBuf>>,
    /// Warnings from trigger pattern and task input analysis.
    pub warnings: Vec<no_mistakes_core::tests::Warning>,
}

pub fn dependency_triggers(
    root: &Path,
    config: &NoMistakesConfig,
    framework: TestFramework,
    changed_files: &[PathBuf],
    discovered_test_files: &HashSet<PathBuf>,
    prepared: &crate::prepared_plan::PreparedTestPlanRequest,
) -> Result<DependencyTriggers> {
    let plan = framework_plan(config, framework);
    dep_triggers_validate::validate_targeted_targets(config, framework, prepared)?;
    dep_triggers_validate::validate_targeted_tests(root, config, framework, prepared)?;
    // Native analysis removes handled inputs from traversal. Restore them for
    // explicit triggers only when the cached revisions could not be compared.
    let unclassified = prepared.collected.files.iter().filter(|path| {
        let handled = match framework {
            TestFramework::Swift => {
                prepared.swift_manifest_analysis.handles(path)
                    || prepared.swift_resolved_analysis.handles(path)
            }
            TestFramework::Dotnet => prepared.dotnet_dependency_analysis.handles(path),
            _ => false,
        };
        handled
            && (prepared.revisions.is_diff_only() || prepared.revisions.read_base(path).is_none())
    });
    let dependency_only_changed_files: Vec<PathBuf> = changed_files
        .iter()
        .chain(unclassified)
        .filter(|path| !prepared.is_dependency_only_manifest(path, Some(framework)))
        .cloned()
        .collect();
    let ignored_sets = ignored_changed_test_sets(
        root,
        &plan.full_suite_triggers.ignore_changed_tests,
        &dependency_only_changed_files,
        prepared,
    )?;
    let mut result = DependencyTriggers::default();
    let mut legacy_match = None;
    let sources = prepared.source_store();
    if let Some(named) = dep_triggers_named::apply_named_triggers(
        root,
        sources,
        plan.full_suite_triggers.triggers.iter().filter(|trigger| {
            !trigger.superseded_by_changes
                || !prepared
                    .changes_input()
                    .is_some_and(|input| input.report.is_ok())
        }),
        &dependency_only_changed_files,
        discovered_test_files,
        &ignored_sets,
        &mut result,
    )? {
        legacy_match = Some(named);
    }
    for (project_name, trigger) in &plan.full_suite_triggers.projects {
        let Some(project) = config.projects.get(project_name) else {
            continue;
        };
        let patterns = project_dependency_patterns(project_name, project, trigger);
        let compiled_patterns = compile_ordered_patterns(&patterns)?;
        let aliases = linked_patterns(
            sources,
            &compiled_patterns,
            None,
            project_name,
            &mut result.warnings,
        );
        for changed in &dependency_only_changed_files {
            let rel = relative_path(root, changed);
            if !matches_change(&aliases, changed, &rel, |path| {
                matches_ordered(&compiled_patterns, path)
            }) {
                continue;
            }
            match trigger {
                TestPlanProjectDependency::Targeted(targeted) => {
                    if structured_trigger_skips_changed_test(
                        changed,
                        discovered_test_files,
                        &ignored_sets,
                        targeted.include_changed_tests,
                    ) {
                        continue;
                    }
                    result
                        .targeted
                        .entry(changed.clone())
                        .or_default()
                        .extend(targeted.targets.iter().cloned());
                }
                // A matching legacy trigger always wins over every targeted
                // trigger, regardless of resource-project map order.
                TestPlanProjectDependency::All(_) | TestPlanProjectDependency::Patterns(_) => {
                    if ignored_changed_test(changed, &ignored_sets) {
                        continue;
                    }
                    legacy_match.get_or_insert_with(|| {
                        (
                            format!("{} project dependency changed: {}", project_name, rel),
                            changed.clone(),
                        )
                    });
                }
            }
        }
    }
    if legacy_match.is_some() {
        result.targeted.clear();
        result.targeted_tests.clear();
    }
    result.fallback = legacy_match;
    Ok(result)
}

pub fn structured_trigger_skips_changed_test(
    changed: &Path,
    discovered_test_files: &HashSet<PathBuf>,
    ignored_sets: &[HashSet<PathBuf>],
    include_changed_tests: Option<bool>,
) -> bool {
    !include_changed_tests.unwrap_or(false)
        && (discovered_test_files.contains(changed) || ignored_changed_test(changed, ignored_sets))
}

pub(super) fn ignored_changed_test(changed: &Path, ignored_sets: &[HashSet<PathBuf>]) -> bool {
    ignored_sets.iter().any(|set| set.contains(changed))
}

pub use no_mistakes_core::tests::plan_config::framework_plan;

fn ignored_changed_test_sets(
    root: &Path,
    ignored: &[TestPlanIgnoredChangedTestsFramework],
    changed_files: &[PathBuf],
    prepared: &crate::prepared_plan::PreparedTestPlanRequest,
) -> Result<Vec<HashSet<PathBuf>>> {
    let mut sets = Vec::new();
    for framework in ignored {
        let runner = ignored_runner(*framework);
        let set = match prepared.discover_runner_tests(runner) {
            // A changed `conftest.py` is a changed test file here, not a trigger.
            Ok(discovered) => discovered
                .tests
                .into_iter()
                .chain(discovered.support)
                .collect(),
            Err(_) => changed_files
                .iter()
                .filter(|path| {
                    let rel = relative_path(root, path);
                    no_mistakes_core::codebase::test_discovery::fallback_runner_match(runner, &rel)
                })
                .cloned()
                .collect(),
        };
        sets.push(set);
    }
    Ok(sets)
}

include!("dep_trigger_patterns.rs");
