use super::{parse_program_with_resolver, ParsedPlaywrightConfig};
use crate::codebase::ts_resolver::{ImportResolver, TsConfig};
use anyhow::Result;
use oxc_ast::ast::Program;
use std::path::Path;

pub(in crate::integration_tests) fn parse_program(
    program: &Program<'_>,
    source: &str,
    path: &Path,
    config_dir: &Path,
    tsconfig: &TsConfig,
    visible_files: Option<&crate::fx::PathSet>,
) -> Result<ParsedPlaywrightConfig> {
    let resolver = match visible_files {
        Some(visible) => ImportResolver::new(tsconfig).with_visible(visible),
        None => ImportResolver::new(tsconfig),
    };
    parse_program_with_resolver(
        program,
        source,
        path,
        config_dir,
        &resolver,
        crate::integration_tests::project_config::DirectoryPolicy::Strict,
    )
}

impl ParsedPlaywrightConfig {
    pub(in crate::integration_tests) fn into_projects(
        self,
        root: &Path,
        config: &str,
    ) -> Vec<crate::integration_tests::types::ConfigProject> {
        self.into_projects_from_visible(root, config, None)
            .expect("regex projection requires the caller-owned visible inventory")
    }
}

#[test]
fn playwright_imported_default_records_the_selection_failure() {
    use crate::integration_tests::{
        prepare_runner_configs, runner_config::take_unresolved_projects,
    };
    use crate::playwright::test_support::fixture_path;
    let root = fixture_path(&["codebase-analysis", "playwright-mixed-projects"]);
    let path = root.join("missing.config.ts");
    let source = crate::playwright::test_support::fixture_source(&[
        "codebase-analysis",
        "playwright-mixed-projects",
        "missing.config.ts",
    ]);
    let tsconfig = TsConfig::default();
    let configs = prepare_runner_configs(
        &root,
        &Default::default(),
        std::slice::from_ref(&path),
        &tsconfig,
    );
    let (issues, _) = configs.with_request_cache(None, || {
        crate::ast::with_program(&path, &source, |program, source| {
            let parsed = parse_program(program, source, &path, &root, &tsconfig, None).unwrap();
            assert!(parsed.projects.is_empty());
        })
        .unwrap();
        take_unresolved_projects()
    });
    assert_eq!(
        issues,
        [
            crate::codebase::playwright_hooks::UnresolvedPlaywrightProject {
                path,
                line: 2,
                cause: crate::codebase::playwright_hooks::UnresolvedPlaywrightCause::Import,
            }
        ]
    );
}

#[test]
fn computed_accessors_preserve_uncertainty_for_root_and_project_directories() {
    use crate::codebase::playwright_hooks::UnresolvedPlaywrightCause;
    use crate::integration_tests::{
        prepare_runner_configs, runner_config::take_unresolved_projects,
    };
    use crate::playwright::test_support::fixture_path;

    let root = fixture_path(&["check-runner", "playwright-computed-accessors"]);
    let tsconfig = TsConfig::default();

    for (file, expected_scopes, expected_cause) in [
        (
            "project-computed.config.ts",
            vec!["sibling"],
            Some(UnresolvedPlaywrightCause::Directory),
        ),
        (
            "project-computed-override.config.ts",
            vec!["sibling"],
            Some(UnresolvedPlaywrightCause::Directory),
        ),
        ("project-computed-settled.config.ts", vec!["settled"], None),
        (
            "root-computed-inherited.config.ts",
            vec!["sibling"],
            Some(UnresolvedPlaywrightCause::Directory),
        ),
        (
            "root-computed-all-explicit.config.ts",
            vec!["sibling"],
            None,
        ),
        ("root-computed-settled.config.ts", vec!["settled"], None),
        (
            "root-computed-empty.config.ts",
            vec![],
            Some(UnresolvedPlaywrightCause::Directory),
        ),
        (
            "root-computed-default.config.ts",
            vec![],
            Some(UnresolvedPlaywrightCause::RootComputedKey),
        ),
    ] {
        let path = root.join(file);
        let source = std::fs::read_to_string(&path).unwrap();
        let configs = prepare_runner_configs(
            &root,
            &Default::default(),
            std::slice::from_ref(&path),
            &tsconfig,
        );
        let first = std::cell::OnceCell::new();
        let ((issues, projects), _) = configs.with_request_cache(None, || {
            let parsed = crate::ast::with_program(&path, &source, |program, source| {
                parse_program_with_resolver(
                    program,
                    source,
                    &path,
                    &root,
                    &ImportResolver::new(&tsconfig),
                    crate::integration_tests::project_config::DirectoryPolicy::KnownOnly(&first),
                )
                .unwrap()
            })
            .unwrap();
            (
                take_unresolved_projects(),
                parsed.into_projects(&root, file),
            )
        });
        assert!(first.get().is_none(), "{file}: {:?}", first.get());
        assert!(!projects.is_empty(), "{file}: expected non-empty projects");
        for project in &projects {
            assert_eq!(
                project.unresolved_directory,
                project.scope.is_none(),
                "{file}: {:?}",
                project.policy_name
            );
        }
        for project in projects.iter().filter(|project| project.scope.is_none()) {
            assert!(project.include.is_empty(), "{file}: {:?}", project.include);
            assert!(project.exclude.is_empty(), "{file}: {:?}", project.exclude);
            assert!(
                project.matcher_warnings.is_empty(),
                "{file}: {:?}",
                project.matcher_warnings
            );
            assert_eq!(project.config.as_deref(), Some(file));
        }
        if file == "project-computed.config.ts" {
            let unknown = projects
                .iter()
                .find(|project| project.scope.is_none())
                .expect("unknown project shell");
            assert_eq!(unknown.policy_name.as_deref(), Some("computed"));
            assert_eq!(unknown.runner_project_arg.as_deref(), Some("computed"));
        }
        let scopes: Vec<_> = projects
            .iter()
            .filter_map(|project| project.scope.as_deref())
            .collect();
        assert_eq!(scopes, expected_scopes, "{file}");
        let actual_cause = issues.first().map(|issue| issue.cause);
        assert_eq!(actual_cause, expected_cause, "{file}: {issues:?}");
    }
}
