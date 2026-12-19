use super::{policy_setups, prefix_globs, ConfigProject};
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::schema::{StringOrList, TestProjectPolicy};
use serde::Deserialize;

#[derive(Deserialize, Default)]
#[serde(default)]
struct Bunfig {
    test: Test,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Test {
    root: Option<String>,
    preload: Option<StringOrList>,
    include: Option<StringOrList>,
    exclude: Option<StringOrList>,
}

pub(super) fn projects(input: ConfigProjectInput<'_>) -> anyhow::Result<Vec<ConfigProject>> {
    let test = toml::from_str::<Bunfig>(input.source)?.test;
    let root = input.root;
    let directory = crate::codebase::ts_resolver::normalize_path(
        &input.config_dir.join(test.root.as_deref().unwrap_or(".")),
    );
    anyhow::ensure!(
        directory.starts_with(root),
        "Bun test root outside repository"
    );
    let scope = relative_slash_path(root, &directory);
    let include = test
        .include
        .map(|patterns| patterns.values())
        .unwrap_or_else(|| {
            vec!["**/*{.test,_test,.spec,_spec}.{js,jsx,ts,tsx,mjs,mts,cjs,cts}".to_owned()]
        });
    let policy = TestProjectPolicy {
        declaration_path: Some(input.path.to_path_buf()),
        setup_files: test
            .preload
            .into_iter()
            .flat_map(|paths| paths.values())
            .map(|path| relative_slash_path(root, &input.config_dir.join(path)))
            .collect(),
        ..Default::default()
    };
    Ok(vec![ConfigProject {
        config: Some(input.raw.to_owned()),
        workspace: false,
        policy_name: None,
        runner_project_arg: None,
        scope: (!scope.is_empty() && scope != ".").then_some(scope),
        include: prefix_globs(root, &directory, &include),
        exclude: prefix_globs(
            root,
            &directory,
            &test.exclude.map(|paths| paths.values()).unwrap_or_default(),
        ),
        directory_fallback: None,
        declared_deadlines: Default::default(),
        matcher_warnings: Vec::new(),
        vitest_concurrent: false,
        vitest_setup: policy_setups::dependencies(root, &policy),
    }])
}

use super::{Framework, ImportResolution, Path};
pub(in crate::integration_tests) struct ConfigProjectInput<'a> {
    pub(in crate::integration_tests) root: &'a Path,
    pub(in crate::integration_tests) framework: Framework,
    pub(in crate::integration_tests) raw: &'a str,
    pub(in crate::integration_tests) path: &'a Path,
    pub(in crate::integration_tests) source: &'a str,
    pub(in crate::integration_tests) config_dir: &'a Path,
    pub(in crate::integration_tests) resolver: &'a dyn ImportResolution,
}
