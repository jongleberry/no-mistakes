use super::*;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::ts_resolver::TsConfigCatalog;
use no_mistakes_core::integration_tests::runner_config::prepare_dynamic_configs;
use no_mistakes_core::integration_tests::types::Framework;

fn facts(root: &Path) -> no_mistakes_core::codebase::check_facts::CheckFactMap {
    no_mistakes_core::codebase::check_facts::collect_check_facts(
        root,
        no_mistakes_core::codebase::ts_source::discover_files(root, &[]),
        no_mistakes_core::codebase::check_facts::CheckFactPlan {
            imports: true,
            dynamic_imports: true,
            source: true,
            ..Default::default()
        },
    )
}

#[test]
fn partial_runner_facts_are_supplemented_by_framework_and_retained() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
            "../../test-cases/codebase-analysis/test-no-unmocked-dynamic-imports-project-setups",
        ),
    );
    let config = no_mistakes_core::config::v2::load_v2_config(
        &root,
        Some(&root.join(".no-mistakes-shared-runner-path.yml")),
    )
    .unwrap();
    let seed = no_mistakes_core::config::v2::load_v2_config(
        &root,
        Some(&root.join(".no-mistakes-shared-runner-seed.yml")),
    )
    .unwrap();
    let mut shared = facts(&root);
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(shared.files());
    let catalog = Arc::new(TsConfigCatalog::forced(&root, Default::default(), None));
    let runner = prepare_dynamic_configs(
        &root,
        &seed,
        shared.files(),
        Arc::clone(&catalog),
        Arc::clone(&sources),
    );
    shared.integration_runner_configs = runner.parse_all().unwrap().file_facts().clone();
    let path = root.join("shared-runner.config.mts");
    let original = shared.integration_runner_configs[&path].projects_for(Framework::Playwright);
    assert!(original.is_some());
    assert!(shared.integration_runner_configs[&path]
        .vitest_projects()
        .is_none());
    let session = AnalysisSession::new(Some(
        no_mistakes_core::diagnostics::InvocationObserver::new(true),
    ));
    let supplemented = no_mistakes_core::codebase::rules::test_no_unmocked_dynamic_imports::supplement_runner_facts(
        &root, &config, &catalog, &shared, &session, &sources,
    )
    .expect("a present path without Vitest results is incomplete");
    let merged = &supplemented.integration_runner_configs[&path];
    let retained = merged.projects_for(Framework::Playwright).unwrap().unwrap();
    let original = original.unwrap().unwrap();
    assert_eq!(retained.len(), original.len());
    assert_eq!(retained[0].policy_name, original[0].policy_name);
    assert_eq!(retained[0].include, original[0].include);
    assert!(merged.vitest_projects().unwrap().is_ok());
    let reads = sources.physical_read_count();
    assert!(no_mistakes_core::codebase::rules::test_no_unmocked_dynamic_imports::supplement_runner_facts(
        &root,
        &config,
        &catalog,
        &supplemented,
        &session,
        &sources,
    )
    .is_none());
    assert_eq!(sources.physical_read_count(), reads);
    assert_eq!(session.work_snapshot().parse_attempts[&path], 1);
    for findings in [
        check_with_facts(&root, &config, None, &shared).unwrap(),
        no_mistakes_core::codebase::rules::run_check_with_facts(
            &root,
            Some(&root.join(".no-mistakes-shared-runner-path.yml")),
            None,
            &shared,
        )
        .unwrap(),
    ] {
        assert_eq!(
            findings
                .iter()
                .map(|finding| finding.file.as_str())
                .collect::<Vec<_>>(),
            vec!["web/covered.test.mts"]
        );
    }
}

#[test]
fn compatibility_runner_catalog_seeds_explicit_config_aliases() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
            "../../test-cases/codebase-analysis/test-no-unmocked-dynamic-imports-runner-aliases",
        ),
    );
    let shared = facts(&root);
    for filename in [".no-mistakes.yml", ".no-mistakes-glob.yml"] {
        let path = root.join(filename);
        let config = no_mistakes_core::config::v2::load_v2_config(&root, Some(&path)).unwrap();
        no_mistakes_core::ast::begin_parse_count_this_thread(&root);
        assert!(check(&root, &config, None).unwrap().is_empty());
        let counts = no_mistakes_core::ast::finish_parse_count(&root);
        for file in [
            "tools/vitest.config.mts",
            "tools/project-definitions.mts",
            "tools/setup.mts",
        ] {
            assert_eq!(counts.get(&root.join(file)), Some(&1), "{counts:?}");
        }
        assert!(check_with_facts(&root, &config, None, &shared)
            .unwrap()
            .is_empty());
        assert!(no_mistakes_core::codebase::rules::run_check_with_facts(
            &root,
            Some(&path),
            None,
            &shared
        )
        .unwrap()
        .is_empty());
    }
}

#[test]
fn prepared_runner_facts_resolve_absolute_configs_under_canonical_root() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
            "../../test-cases/codebase-analysis/test-no-unmocked-dynamic-imports-project-setups",
        ),
    );
    let canonical_root = std::fs::canonicalize(&root).unwrap();
    let mut config = no_mistakes_core::config::v2::load_v2_config(
        &canonical_root,
        Some(&canonical_root.join(".no-mistakes-shared-runner-path.yml")),
    )
    .unwrap();
    let abs_config = no_mistakes_invocation::RepoPath::slash_portable_display(
        &root.join("shared-runner.config.mts"),
    );
    config.tests.vitest.configs = Some(no_mistakes_core::config::v2::schema::StringOrList::One(
        abs_config.clone(),
    ));
    config.tests.playwright.configs = Some(
        no_mistakes_core::config::v2::schema::StringOrList::One(abs_config),
    );
    let mut shared = facts(&canonical_root);
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(shared.files());
    let catalog = Arc::new(TsConfigCatalog::forced(
        &canonical_root,
        Default::default(),
        None,
    ));
    shared.integration_runner_configs =
        prepare_dynamic_configs(&canonical_root, &config, shared.files(), catalog, sources)
            .parse_all()
            .unwrap()
            .file_facts()
            .clone();
    let findings = check_with_facts(&canonical_root, &config, None, &shared).unwrap();
    assert_eq!(
        findings
            .iter()
            .map(|finding| finding.file.as_str())
            .collect::<Vec<_>>(),
        vec!["web/covered.test.mts"]
    );
}
