//! Which bundled rules skills cover what an `impacted-checks` run found.
//!
//! Every signal is a fact the run already has: a framework whose plan selected tests, a changed
//! file inside a configured scope (`ci` directories, project `postgres.sqlInclude`, project
//! `queues` globs), a changed file the lockfile classifier or the dependency rules recognize, or
//! a generic check named after a `check` rule. There is no table from file extension to topic.
//! Frameworks, languages and topics with no signal here get no pointer.
use super::super::{CheckCommand, ImpactedChecksSkill};
use no_mistakes_actions_engine::file_matching::is_workflow_or_action_path;
use no_mistakes_core::codebase::dependencies::graph::prefix_project_globs;
use no_mistakes_core::codebase::lockfile::detect_planning_manager;
use no_mistakes_core::codebase::rules::rule_skills::rule_skill;
use no_mistakes_core::config::v2::postgres_project_pattern;
use no_mistakes_core::config::v2::schema::{NoMistakesConfig, Project};
use no_mistakes_core::tests::TestFramework;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Skills for the tests a framework's plan selected. Frameworks absent here have no bundled
/// skill that covers their tests.
pub(super) const FRAMEWORK_SKILLS: &[(TestFramework, &[&str])] = &[
    (TestFramework::Vitest, &["testing-rules"]),
    (TestFramework::Bun, &["testing-rules"]),
    (TestFramework::Node, &["testing-rules"]),
    (TestFramework::Jest, &["testing-rules"]),
    (
        TestFramework::Playwright,
        &["playwright-rules", "testing-rules"],
    ),
    (TestFramework::Swift, &["testing-rules"]),
    (TestFramework::Dotnet, &["testing-rules"]),
];

pub(super) struct SkillSignals<'a> {
    pub config: &'a NoMistakesConfig,
    pub changed_files: &'a [String],
    /// Selected test files per framework whose plan produced commands.
    pub framework_files: &'a [(TestFramework, Vec<String>)],
    /// The configured generic checks before same-command checks merge, so each keeps its name.
    pub generic_checks: &'a [CheckCommand],
}

/// One entry per skill, sorted by name; each lists the report files that triggered it.
pub(super) fn impacted_skills(signals: &SkillSignals<'_>) -> Vec<ImpactedChecksSkill> {
    let mut found: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    let mut add = |skill: &'static str, files: &mut dyn Iterator<Item = &str>| {
        found
            .entry(skill)
            .or_default()
            .extend(files.map(str::to_owned));
    };
    for (framework, files) in signals.framework_files {
        let skills = FRAMEWORK_SKILLS
            .iter()
            .find(|(known, _)| known == framework);
        for skill in skills.map_or(&[][..], |(_, skills)| *skills) {
            add(skill, &mut files.iter().map(String::as_str));
        }
    }
    for check in signals.generic_checks {
        if let Some(skill) = rule_skill(&check.name) {
            add(skill, &mut check.files.iter().map(String::as_str));
        }
    }
    let changed = || signals.changed_files.iter().map(String::as_str);
    add(
        "github-actions-rules",
        &mut changed().filter(|file| is_actions_file(signals.config, file)),
    );
    add(
        "dependency-rules",
        &mut changed().filter(|file| is_dependency_file(file)),
    );
    let postgres = project_matcher(signals.config, |project| {
        let postgres = project.postgres.as_ref()?;
        Some(
            postgres
                .sql_include
                .iter()
                .map(|pattern| postgres_project_pattern(project.root.as_deref(), pattern))
                .collect(),
        )
    });
    add(
        "postgresql-rules",
        &mut changed().filter(|file| postgres(file)),
    );
    let queues = project_matcher(signals.config, |project| {
        let queues = &project.queues;
        Some(prefix_project_globs(
            project.root.as_deref(),
            &[queues.enqueue_globs(), queues.worker_globs()].concat(),
        ))
    });
    add("queue-rules", &mut changed().filter(|file| queues(file)));
    found
        .into_iter()
        .filter(|(_, files)| !files.is_empty())
        .map(|(name, files)| ImpactedChecksSkill {
            name: name.to_owned(),
            files: files.into_iter().collect(),
        })
        .collect()
}

/// A workflow or composite action the `ci` configuration or the GitHub Actions rules scope.
///
/// Like `ci_graph`, a workflow directory holds YAML files directly (`.` is the repository root)
/// and an action directory holds anything beneath it.
fn is_actions_file(config: &NoMistakesConfig, file: &str) -> bool {
    let dir_of = |dir: &str| {
        let dir = dir.trim_start_matches("./").trim_end_matches('/');
        if dir == "." { "" } else { dir }.to_owned()
    };
    let parent = file.rsplit_once('/').map_or("", |(parent, _)| parent);
    let lower = file.to_ascii_lowercase();
    let yaml = lower.ends_with(".yml") || lower.ends_with(".yaml");
    (yaml
        && config
            .ci
            .workflow_dirs
            .iter()
            .any(|dir| dir_of(dir) == parent))
        || config.ci.action_dirs.iter().any(|dir| {
            let dir = dir_of(dir);
            dir.is_empty()
                || file
                    .strip_prefix(&dir)
                    .is_some_and(|rest| rest.starts_with('/'))
        })
        || is_workflow_or_action_path(file, Path::new(file))
}

/// A package manifest or a lockfile of a package manager the planner understands.
fn is_dependency_file(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    name == "package.json"
        || detect_planning_manager(name).is_some()
        || no_mistakes_core::tests::lockfile_changes::native_manager(name).is_some()
}

/// Matches a file against the repository-relative globs `select` resolves for each project.
fn project_matcher(
    config: &NoMistakesConfig,
    select: impl Fn(&Project) -> Option<Vec<String>>,
) -> impl Fn(&str) -> bool {
    let patterns: Vec<String> = config
        .projects
        .values()
        .filter_map(select)
        .flatten()
        .collect();
    let set = super::generic::build_globset(&patterns).ok().flatten();
    move |file| set.as_ref().is_some_and(|set| set.is_match(file))
}

#[cfg(test)]
#[path = "skills_tests.rs"]
mod tests;
