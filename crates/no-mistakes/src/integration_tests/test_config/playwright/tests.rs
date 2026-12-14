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
