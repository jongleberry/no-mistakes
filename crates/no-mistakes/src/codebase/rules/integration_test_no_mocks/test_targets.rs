use crate::codebase::test_discovery::{self, NamedProjects, RunnerProjects, TestRunner};
use crate::codebase::ts_source::{relative_slash_path, VisiblePathSnapshot};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) struct TestTarget<'a> {
    runner: TestRunner,
    names: &'a [String],
    allow_fallback: bool,
    projects: Arc<NamedProjects>,
}

/// Loads the projects of every runner that an entry of this rule names.
pub(in crate::codebase::rules) fn runner_projects(
    root: &Path,
    config: &NoMistakesConfig,
    visible: &[PathBuf],
    tsconfig: &crate::codebase::ts_resolver::TsConfig,
) -> RunnerProjects {
    let mut loaded = RunnerProjects::default();
    for rule in config.rule_applications(super::RULE_ID) {
        for (runner, _, _) in selected_runners(rule) {
            let slot = match runner {
                TestRunner::Bun => &mut loaded.bun,
                TestRunner::Vitest => &mut loaded.vitest,
                _ => &mut loaded.playwright,
            };
            slot.get_or_insert_with(|| {
                Arc::new(NamedProjects::load(root, config, runner, visible, tsconfig))
            });
        }
    }
    if config.rule_configured(super::super::VITEST_PROJECT_MAPPING) {
        loaded.playwright.get_or_insert_with(|| {
            Arc::new(NamedProjects::load(
                root,
                config,
                TestRunner::Playwright,
                visible,
                tsconfig,
            ))
        });
    }
    loaded
}

pub(super) fn load<'a>(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &'a RuleDef,
    snapshot: &VisiblePathSnapshot,
) -> Vec<TestTarget<'a>> {
    load_with(config, rule, |runner| {
        NamedProjects::from_snapshot(root, config, runner, snapshot)
    })
}

pub(super) fn load_from_files<'a>(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &'a RuleDef,
    visible: &[PathBuf],
) -> Vec<TestTarget<'a>> {
    load_with(config, rule, |runner| {
        let tsconfig = test_discovery::resolve_tsconfig_lossy(root, visible);
        NamedProjects::load(root, config, runner, visible, &tsconfig)
    })
}

fn load_with<'a>(
    config: &NoMistakesConfig,
    rule: &'a RuleDef,
    load: impl Fn(TestRunner) -> NamedProjects,
) -> Vec<TestTarget<'a>> {
    selected_runners(rule)
        .map(|(runner, _, names)| TestTarget {
            runner,
            names,
            allow_fallback: names.iter().any(|name| configured(config, runner, name)),
            projects: prepared(config, runner)
                .cloned()
                .unwrap_or_else(|| Arc::new(load(runner))),
        })
        .collect()
}

pub(super) fn selected_match(
    root: &Path,
    config: &NoMistakesConfig,
    targets: &[TestTarget<'_>],
    path: &Path,
) -> bool {
    let rel = relative_slash_path(root, path);
    targets.iter().any(|target| {
        let fallback =
            target.allow_fallback && test_discovery::fallback_runner_match(target.runner, &rel);
        target
            .projects
            .is_match(config, target.names, path, &rel, fallback)
    })
}

/// Named projects that select no file, because no configuration declares them.
pub(in crate::codebase::rules) fn unknown_projects(
    config: &NoMistakesConfig,
    rule: &RuleDef,
) -> Vec<(&'static str, usize, String)> {
    let mut unknown = Vec::new();
    for (runner, key, names) in selected_runners(rule) {
        let projects = prepared(config, runner);
        for (index, name) in names.iter().enumerate() {
            if !configured(config, runner, name)
                && !projects.is_some_and(|projects| projects.contains(name))
            {
                unknown.push((key, index, name.clone()));
            }
        }
    }
    unknown
}

/// The unread Vitest configs that can hide tests of a named project. A project with
/// its own `include` in `tests.vitest.projects` does not depend on a config.
pub(in crate::codebase::rules) fn unread_vitest_configs(
    config: &NoMistakesConfig,
) -> Option<&BTreeMap<PathBuf, u32>> {
    let declared = |name: &String| {
        let policy = config.tests.vitest.projects.get(name);
        policy.is_some_and(|policy| !policy.include.is_empty())
    };
    let depends = config
        .rule_applications(super::RULE_ID)
        .into_iter()
        .any(|rule| !rule.tests.vitest.iter().all(declared));
    let projects = config
        .runner_projects
        .get::<RunnerProjects>()
        .and_then(|projects| projects.vitest.as_ref())?;
    depends.then(|| projects.unresolved())
}

fn prepared(config: &NoMistakesConfig, runner: TestRunner) -> Option<&Arc<NamedProjects>> {
    let projects = config.runner_projects.get::<RunnerProjects>()?;
    match runner {
        TestRunner::Bun => projects.bun.as_ref(),
        TestRunner::Vitest => projects.vitest.as_ref(),
        _ => projects.playwright.as_ref(),
    }
}

fn selected_runners(rule: &RuleDef) -> impl Iterator<Item = (TestRunner, &'static str, &[String])> {
    [
        (TestRunner::Bun, "bun", rule.tests.bun.as_slice()),
        (TestRunner::Vitest, "vitest", rule.tests.vitest.as_slice()),
        (
            TestRunner::Playwright,
            "playwright",
            rule.tests.playwright.as_slice(),
        ),
    ]
    .into_iter()
    .filter(|(_, _, names)| !names.is_empty())
}

fn configured(config: &NoMistakesConfig, runner: TestRunner, name: &str) -> bool {
    match runner {
        TestRunner::Bun => config.tests.bun.projects.contains_key(name),
        TestRunner::Vitest => config.tests.vitest.projects.contains_key(name),
        _ => config.tests.playwright.projects.contains_key(name),
    }
}
