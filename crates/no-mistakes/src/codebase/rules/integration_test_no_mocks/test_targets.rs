use crate::codebase::test_discovery::{self, NamedProjects, TestRunner};
use crate::codebase::ts_source::{relative_slash_path, VisiblePathSnapshot};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use std::path::Path;

pub(super) struct TestTarget<'a> {
    runner: TestRunner,
    names: &'a [String],
    allow_fallback: bool,
    projects: NamedProjects,
}

pub(super) fn load<'a>(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &'a RuleDef,
) -> Vec<TestTarget<'a>> {
    let visible = VisiblePathSnapshot::new(root).paths_for(root);
    selected_runners(rule)
        .map(|(runner, _, names)| TestTarget {
            runner,
            names,
            allow_fallback: names.iter().any(|name| configured(config, runner, name)),
            projects: NamedProjects::load(root, config, runner, names, &visible),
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
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    visible: &[std::path::PathBuf],
) -> Vec<(&'static str, usize, String)> {
    let mut unknown = Vec::new();
    for (runner, key, names) in selected_runners(rule) {
        if names.iter().all(|name| configured(config, runner, name)) {
            continue;
        }
        let projects = NamedProjects::load(root, config, runner, names, visible);
        for (index, name) in names.iter().enumerate() {
            if !configured(config, runner, name) && !projects.contains(name) {
                unknown.push((key, index, name.clone()));
            }
        }
    }
    unknown
}

fn selected_runners(rule: &RuleDef) -> impl Iterator<Item = (TestRunner, &'static str, &[String])> {
    [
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
        TestRunner::Vitest => config.tests.vitest.projects.contains_key(name),
        _ => config.tests.playwright.projects.contains_key(name),
    }
}
