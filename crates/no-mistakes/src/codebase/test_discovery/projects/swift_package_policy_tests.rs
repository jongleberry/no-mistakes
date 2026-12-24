use super::{runner_projects_from_visible, ConfigProject, TestRunner};
use crate::config::v2::schema::{NoMistakesConfig, TestProjectPolicy};
use anyhow::Result;
use std::path::Path;

fn runner_projects(
    root: &Path,
    config: &NoMistakesConfig,
    runner: TestRunner,
) -> Result<Vec<ConfigProject>> {
    let visible_paths = crate::codebase::ts_source::discover_visible_paths(root);
    let tsconfig =
        crate::codebase::ts_resolver::resolve_tsconfig_from_visible(None, root, &visible_paths)?;
    runner_projects_from_visible(root, config, runner, &visible_paths, &tsconfig)
}

/// A trailing slash trims before the boundary check. `.` matches `./Tests/**`
/// because the remainder starts with `/`, and it does not match `Tests/**`.
/// A `*` inside the package segment misses, so `clients/core*/Tests/**` falls
/// back to the first package. `""` and `"/"` both match every include.
#[test]
fn swift_project_policy_matches_trimmed_package_boundaries() {
    let cases = [
        (
            vec!["other".to_string(), "clients/core/".to_string()],
            "clients/core/Tests/**",
            "clients/core",
        ),
        (
            vec!["other".to_string(), ".".to_string()],
            "./Tests/**",
            ".",
        ),
        (
            vec!["other".to_string(), "./clients/core".to_string()],
            "./clients/core/Tests/**",
            "./clients/core",
        ),
        (
            vec!["./clients".to_string(), "clients/a".to_string()],
            "clients/a/Tests/**",
            "clients/a",
        ),
        (
            vec![".".to_string(), "./a".to_string()],
            "./a/Tests/**",
            "./a",
        ),
        (
            vec!["first".to_string(), "clients/core".to_string()],
            "clients/core-extra/**",
            "first",
        ),
        (
            vec!["first".to_string(), "clients/core".to_string()],
            "clients/core*/Tests/**",
            "first",
        ),
        (
            vec!["first".to_string(), ".".to_string()],
            "Tests/**",
            "first",
        ),
        (
            vec!["clients/core".to_string(), "".to_string()],
            "Tests/**",
            "",
        ),
        (
            vec!["clients/core".to_string(), "/".to_string()],
            "other/**",
            "",
        ),
    ];

    for (packages, include, expected) in cases {
        let root = Path::new("");
        let mut config = NoMistakesConfig::default();
        config.tests.swift.packages = packages;
        config.tests.swift.projects.insert(
            "policy".to_string(),
            TestProjectPolicy {
                include: vec![include.to_string()],
                ..Default::default()
            },
        );
        let projects = runner_projects(root, &config, TestRunner::Swift).unwrap();
        let policy = projects
            .iter()
            .find(|project| project.policy_name.as_deref() == Some("policy"))
            .expect(include);
        assert_eq!(
            policy.config.as_deref(),
            Some(expected),
            "{include} should resolve to {expected}"
        );
    }
}

/// The project key is a package match on its own. An include outside that
/// package does not fall back to the first package. A longer include prefix
/// still wins over a shorter key.
#[test]
fn swift_project_policy_keeps_a_package_named_by_the_project_key() {
    let outside = named_policy_package(
        vec!["first".to_string(), "clients/core".to_string()],
        "clients/core",
        "other/Tests/**",
    );
    assert_eq!(outside.as_deref(), Some("clients/core"));

    let longer = named_policy_package(
        vec!["clients".to_string(), "clients/core".to_string()],
        "clients",
        "clients/core/Tests/**",
    );
    assert_eq!(longer.as_deref(), Some("clients/core"));

    let backslash = named_policy_package(
        vec!["clients/ui".to_string(), r"clients\core".to_string()],
        r"clients\core",
        "./clients/core/Tests/**/*.swift",
    );
    assert_eq!(backslash.as_deref(), Some("clients/core"));
}

fn named_policy_package(packages: Vec<String>, name: &str, include: &str) -> Option<String> {
    let mut config = NoMistakesConfig::default();
    config.tests.swift.packages = packages;
    config.tests.swift.projects.insert(
        name.to_string(),
        TestProjectPolicy {
            include: vec![include.to_string()],
            ..Default::default()
        },
    );
    runner_projects(Path::new(""), &config, TestRunner::Swift)
        .unwrap()
        .into_iter()
        .find(|project| project.policy_name.as_deref() == Some(name))
        .and_then(|project| project.config)
}
