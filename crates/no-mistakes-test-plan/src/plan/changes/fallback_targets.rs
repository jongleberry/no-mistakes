use super::{framework_plan, relative_path, test_runner, PreparedTestPlanRequest, TestFramework};
use crate::configured_plan::dep_triggers::{compile_ordered_patterns, matches_ordered};
use no_mistakes_core::changes::config::ChangeCategory;
use no_mistakes_core::codebase::test_discovery::{DiscoveredTests, TestExecutionTarget};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

type RunnerTargets = BTreeMap<&'static str, BTreeSet<String>>;

#[derive(Default)]
pub(super) struct FallbackScope {
    targets: RunnerTargets,
    tests: BTreeMap<&'static str, BTreeSet<PathBuf>>,
}

impl FallbackScope {
    pub(super) fn allows_target(&self, path: &Path, target: &TestExecutionTarget) -> bool {
        let runner = target.runner.as_str();
        self.tests
            .get(runner)
            .is_some_and(|paths| paths.contains(path))
            || target.project.as_deref().is_some_and(|name| {
                self.targets
                    .get(runner)
                    .is_some_and(|names| names.contains(name))
            })
    }

    pub(super) fn matches_untargeted_test(
        &self,
        path: &Path,
        discovered: &DiscoveredTests,
    ) -> bool {
        discovered
            .targets_by_path
            .get(path)
            .is_none_or(Vec::is_empty)
            && self.tests.values().any(|paths| paths.contains(path))
    }

    pub(super) fn label(&self) -> &'static str {
        match (self.targets.is_empty(), self.tests.is_empty()) {
            (true, false) => "configured trigger tests",
            (false, true) => "configured runner targets",
            _ => "configured runner targets and trigger tests",
        }
    }
}

pub(super) fn resolve(
    prepared: &PreparedTestPlanRequest,
    frameworks: &[TestFramework],
    category: &ChangeCategory,
    discovered: &DiscoveredTests,
) -> Result<Option<FallbackScope>, String> {
    let Some(name) = category.fallback.as_deref() else {
        return Ok(None);
    };
    if name == "full-suite" {
        return Ok(None);
    }
    let mut scope = FallbackScope::default();
    for &framework in frameworks {
        let Some((trigger_index, trigger)) = framework_plan(&prepared.config, framework)
            .full_suite_triggers
            .triggers
            .iter()
            .enumerate()
            .find(|(_, trigger)| trigger.name == name)
        else {
            continue;
        };
        if trigger.targets.is_empty() && trigger.tests.is_empty() {
            return Ok(None);
        }
        let runner = test_runner(framework);
        let runner_key = runner.as_str();
        if !trigger.targets.is_empty() {
            scope
                .targets
                .insert(runner_key, trigger.targets.iter().cloned().collect());
        }
        if !trigger.tests.is_empty() {
            let compiled = compile_ordered_patterns(&trigger.tests).map_err(|error| {
                format!("Invalid `tests` glob in fallback trigger `{name}`: {error}")
            })?;
            let unfiltered = prepared
                .discover_tests(framework)
                .map_err(|error| error.to_string())?;
            let unfiltered_rel: Vec<String> = unfiltered
                .tests
                .iter()
                .map(|path| relative_path(&prepared.root, path))
                .collect();
            let config_label = prepared.config_path().map_or_else(
                || "<in-memory config>".to_string(),
                |path| path.display().to_string(),
            );
            crate::configured_plan::dep_triggers::dep_triggers_validate::check_trigger_test_patterns(
                &config_label,
                runner_key,
                trigger_index,
                &trigger.tests,
                &compiled,
                &unfiltered_rel,
            )
            .map_err(|error| error.to_string())?;
            let matched: BTreeSet<PathBuf> = discovered
                .tests
                .iter()
                .filter(|path| {
                    frameworks.len() == 1
                        || discovered
                            .targets_by_path
                            .get(*path)
                            .is_some_and(|targets| targets.iter().any(|t| t.runner == runner_key))
                })
                .filter(|path| matches_ordered(&compiled, &relative_path(&prepared.root, path)))
                .cloned()
                .collect();
            scope.tests.insert(runner_key, matched);
        }
    }
    if scope.targets.is_empty() && scope.tests.is_empty() {
        return Err(format!("No fallback trigger named `{name}`"));
    }
    let discovered_projects = discovered
        .targets_by_path
        .values()
        .flatten()
        .filter_map(|target| Some((target.runner.as_str(), target.project.as_deref()?)))
        .collect::<BTreeSet<_>>();
    for (runner, projects) in &scope.targets {
        for project in projects {
            if !discovered_projects.contains(&(*runner, project.as_str())) {
                return Err(format!(
                    "Fallback trigger `{name}` has no discovered tests for {runner} project `{project}`"
                ));
            }
        }
    }
    Ok(Some(scope))
}
