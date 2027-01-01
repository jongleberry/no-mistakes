use no_mistakes_core::codebase::rules::run_check;
use no_mistakes_core::config::v2::NoMistakesConfig;
use std::path::PathBuf;

fn fixture_root() -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &no_mistakes_core::test_support::rule_fixture_root(super::RULE_ID)
            .with_file_name("explicit-playwright-project")
            .join("fixture"),
    )
}

fn fixture_findings(
    case: &str,
) -> anyhow::Result<Vec<no_mistakes_rule_kernel::finding::RuleFinding>> {
    run_check(
        &fixture_root(),
        Some(&super::tests::forbidden_calls_case(case)),
        None,
    )
}

#[test]
fn explicit_playwright_roots_still_reject_unknown_names() {
    crate::tests::ensure_installed();
    let error = fixture_findings("explicit-playwright-unknown").unwrap_err();

    assert!(
        error.to_string().contains("names an unknown project"),
        "{error:#}"
    );
}

#[test]
fn prepared_catalog_merges_explicit_projects_without_runner_configs() {
    crate::tests::ensure_installed();
    let root = fixture_root();
    let visible = no_mistakes_core::codebase::ts_source::discover_files(&root, &[]);
    let snapshot =
        no_mistakes_core::codebase::ts_source::VisiblePathSnapshot::from_paths(&root, &visible);
    let tsconfig = no_mistakes_core::codebase::ts_resolver::TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        ..Default::default()
    };
    let tsconfig_catalog =
        no_mistakes_core::codebase::ts_resolver::TsConfigCatalog::forced(&root, tsconfig, None);
    let config: NoMistakesConfig = serde_yaml::from_str(
        "tests:\n  playwright:\n    configs: missing.config.ts\n    projects:\n      custom:\n        include: [src/custom.spec.ts]",
    )
    .unwrap();
    let catalog = no_mistakes_core::codebase::rules::prepare_playwright_project_catalog(
        &root,
        &config,
        &snapshot,
        &tsconfig_catalog,
    );

    assert!(catalog.config_projects().unwrap().is_empty());
    let matched = catalog
        .matching_files(&root, &["custom".to_string()], &visible)
        .unwrap()
        .0;
    assert_eq!(
        matched,
        vec![root.join("src/custom.spec.ts")],
        "{matched:?}"
    );
}

#[test]
fn prepared_catalog_surfaces_missing_runner_config_errors() {
    crate::tests::ensure_installed();
    let root = fixture_root();
    let visible = no_mistakes_core::codebase::ts_source::discover_files(&root, &[]);
    let snapshot =
        no_mistakes_core::codebase::ts_source::VisiblePathSnapshot::from_paths(&root, &visible);
    let tsconfig = no_mistakes_core::codebase::ts_resolver::TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        ..Default::default()
    };
    let tsconfig_catalog =
        no_mistakes_core::codebase::ts_resolver::TsConfigCatalog::forced(&root, tsconfig, None);
    let config: NoMistakesConfig =
        serde_yaml::from_str("tests:\n  playwright:\n    configs: missing.config.ts").unwrap();
    let catalog = no_mistakes_core::codebase::rules::prepare_playwright_project_catalog(
        &root,
        &config,
        &snapshot,
        &tsconfig_catalog,
    );

    let error = catalog.config_projects().unwrap_err();
    assert!(error.to_string().contains("does not exist"), "{error:#}");
}
