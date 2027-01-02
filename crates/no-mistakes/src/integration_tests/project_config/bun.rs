use super::{prefix_globs, ConfigProject};
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::schema::StringOrList;
use crate::integration_tests::types::{VitestSetupDependency, VitestSetupField};
use serde::Deserialize;
use std::collections::BTreeSet;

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
    #[serde(rename = "pathIgnorePatterns")]
    path_ignore_patterns: Option<StringOrList>,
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
    // Bun executes `--config=<path>` from the repository root, so preload
    // specifiers resolve from `root` rather than `config_dir`.
    let mut setups: Vec<VitestSetupDependency> = test
        .preload
        .into_iter()
        .flat_map(|paths| paths.values())
        .map(|specifier| VitestSetupDependency {
            field: VitestSetupField::SetupFiles,
            specifier: Some(specifier),
            dynamic_expression: None,
            needs_final_catalog_reparse: false,
            unresolved_config_extends: None,
            config_extends_provenance: false,
            resolved_path: None,
            resolution_base: root.to_path_buf(),
            declaration_path: input.path.to_path_buf(),
            declaration_line: 0,
            trigger_paths: BTreeSet::from([input.path.to_path_buf()]),
            resolver_candidate_paths: BTreeSet::new(),
            conservative_specifiers: BTreeSet::new(),
            transitive_trigger_paths: BTreeSet::new(),
        })
        .collect();
    crate::integration_tests::resolve_setup_dependencies(
        setups.iter_mut(),
        root,
        root,
        input.resolver,
    );
    let mut exclude = prefix_globs(
        root,
        &directory,
        &test.exclude.map(|paths| paths.values()).unwrap_or_default(),
    );
    // Bun matches from the command's working directory even with test.root.
    // A matched directory also prunes its entire subtree.
    for pattern in test
        .path_ignore_patterns
        .map(|patterns| patterns.values())
        .unwrap_or_default()
    {
        // The shared runner matcher lets * cross separators and strips ./.
        // Keep tests eligible when that could exclude more than Bun does.
        if pattern.starts_with("./")
            || pattern
                .split('/')
                .any(|part| part != "**" && part.contains(['*', '?', '[', '{', '\\', '!']))
        {
            continue;
        }
        exclude.push(format!("{pattern}/**"));
        exclude.push(pattern);
    }
    Ok(vec![ConfigProject {
        config: Some(input.raw.to_owned()),
        run_config: None,
        workspace: false,
        policy_name: None,
        runner_project_arg: None,
        scope: Some(scope),
        include: prefix_globs(root, &directory, &include),
        exclude,
        jest: None,
        directory_fallback: None,
        declared_deadlines: Default::default(),
        unproven_include: Vec::new(),
        any_folder: Default::default(),
        matcher_warnings: Vec::new(),
        vitest_conditions: Default::default(),
        jest_environment: Default::default(),
        runtime_aliases: Default::default(),
        unread_vitest_aliases: Vec::new(),
        additional_suites: Vec::new(),
        vitest_concurrent: false,
        playwright_storage_state: None,
        playwright_patterns: None,
        playwright_dependencies: Vec::new(),
        playwright_name_unresolved: false,
        vitest_setup: setups,
        module_name_mapper: Vec::new(),
    }])
}

use super::{Framework, ImportResolution, Path};
#[derive(Clone, Copy)]
pub(in crate::integration_tests) struct ConfigProjectInput<'a> {
    pub(in crate::integration_tests) root: &'a Path,
    pub(in crate::integration_tests) framework: Framework,
    pub(in crate::integration_tests) raw: &'a str,
    pub(in crate::integration_tests) path: &'a Path,
    pub(in crate::integration_tests) source: &'a str,
    pub(in crate::integration_tests) config_dir: &'a Path,
    pub(in crate::integration_tests) resolver: &'a dyn ImportResolution,
}
