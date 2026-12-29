use no_mistakes::codebase::check_facts::CheckFactPlan;
use no_mistakes::config::v2::NoMistakesConfig;
use std::path::PathBuf;
use std::sync::Arc;

type CompanionFixtureInputs = (
    PathBuf,
    NoMistakesConfig,
    Vec<PathBuf>,
    Arc<no_mistakes::codebase::ts_source::SourceStore>,
);

fn companion_fixture() -> CompanionFixtureInputs {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/performance/required-companion-imports"),
    );
    let config = no_mistakes::config::v2::load_v2_config(&root, None).unwrap();
    let snapshot = no_mistakes::codebase::ts_source::VisiblePathSnapshot::new(&root);
    let files = snapshot.paths_for(&root).as_ref().clone();
    let sources = snapshot.source_store_for(&root);
    (root, config, files, sources)
}

#[test]
fn production_only_demand_never_copies_companion_membership() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/performance/dependency-checks");
    let config = no_mistakes::config::v2::load_v2_config(&root, None).unwrap();
    let snapshot = no_mistakes::codebase::ts_source::VisiblePathSnapshot::new(&root);
    let files = snapshot.paths_for(&root).as_ref().clone();
    let paths = no_mistakes::codebase::rules::production_dependency_declarations::required_import_fact_files(
        &root, &config, &files,
    ).unwrap();
    assert!(!paths.is_empty());
    let mut plan = CheckFactPlan {
        production_import_paths: Arc::clone(&paths),
        ..Default::default()
    };
    let mut demand = super::prepare(&root, &config, &mut plan, false, false).unwrap();
    assert!(demand.needs_shared_facts());
    assert!(demand.companion_import_files.is_empty());
    demand.include_companion_plan(&plan);
    assert!(demand.companion_import_files.is_empty());
    assert_eq!(demand.primary_files(files.clone()), files);
    assert!(Arc::ptr_eq(&paths, &plan.production_import_paths));
}

#[test]
fn companion_demand_does_not_copy_membership_for_a_complete_primary_scope() {
    let (root, config, files, sources) = companion_fixture();
    let mut plan = CheckFactPlan {
        symbols: true,
        ..Default::default()
    };
    let mut demand = super::prepare(&root, &config, &mut plan, false, false).unwrap();
    no_mistakes::codebase::rules::required_companion_imports::configure_fact_plan(
        &root, &config, &files, &sources, &mut plan,
    )
    .unwrap();
    assert_eq!(plan.production_import_paths.len(), 4);
    demand.include_companion_plan(&plan);
    assert!(demand.has_companion_plan);
    assert!(demand.companion_import_files.is_empty());
    assert_eq!(demand.primary_files(files.clone()), files);
    // Preparing an already-unioned plan has the same complete-scope behavior.
    let demand = super::prepare(&root, &config, &mut plan, false, false).unwrap();
    assert!(demand.has_companion_plan);
    assert!(demand.companion_import_files.is_empty());
}

#[test]
fn companion_only_demand_retains_its_selected_primary_scope() {
    let (root, config, files, sources) = companion_fixture();
    let mut plan = CheckFactPlan::default();
    let mut demand = super::prepare(&root, &config, &mut plan, false, false).unwrap();
    assert!(!demand.needs_shared_facts());
    no_mistakes::codebase::rules::required_companion_imports::configure_fact_plan(
        &root, &config, &files, &sources, &mut plan,
    )
    .unwrap();
    demand.include_companion_plan(&plan);
    assert!(demand.needs_shared_facts());
    assert_eq!(demand.companion_import_files.len(), 4);
    let expected = (0..4)
        .map(|index| root.join(format!("stories/group{index}.stories.ts")))
        .collect::<Vec<_>>();
    assert_eq!(demand.primary_files(files), expected);
    assert_eq!(plan.production_import_paths.len(), 4);
}

#[test]
fn prepare_surfaces_invalid_finite_set_options() {
    let config: NoMistakesConfig = serde_yaml::from_str(
        r#"
rules:
  - rule: finite-set-consistency
    scope: repository
    options:
      sets: false
"#,
    )
    .unwrap();
    let mut plan = CheckFactPlan::default();

    let error = crate::check_runner::finite_set_plan::prepare(
        std::path::Path::new("/repo"),
        &config,
        &mut plan,
        false,
        false,
    )
    .err()
    .expect("invalid finite-set options must fail fact planning");

    assert!(error.to_string().contains("options.sets"), "{error:#}");
}

#[test]
fn explicit_runner_deadline_demand_does_not_admit_unrelated_primary_sources() {
    use no_mistakes::config::v2::schema::StringOrList;
    use std::sync::Arc;
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/integration-tests/declared-deadlines/fixture"),
    );
    let configured = root.join("vitest.negative.ts");
    let unrelated = root.join("budgets.ts");
    let paths = vec![configured.clone(), unrelated.clone()];
    let sources = Arc::new(no_mistakes::codebase::ts_source::SourceStore::new(
        Arc::new(no_mistakes::codebase::ts_source::FileInventory::from_paths(
            &paths,
        )),
    ));
    let catalog = Arc::new(
        no_mistakes::codebase::ts_resolver::TsConfigCatalog::from_visible(
            &root,
            std::slice::from_ref(&root),
            &paths,
        ),
    );
    let mut config = NoMistakesConfig::default();
    config.tests.vitest.configs = Some(StringOrList::One("vitest.negative.ts".into()));
    let mut plan = CheckFactPlan {
        integration_runner_configs: Some(Arc::new(
            no_mistakes::integration_tests::prepare_runner_configs_with_deadline_evidence(
                &root, &config, &paths, catalog, sources,
            ),
        )),
        ..Default::default()
    };
    let demand =
        crate::check_runner::finite_set_plan::prepare(&root, &config, &mut plan, false, false)
            .unwrap();
    assert!(demand.needs_shared_facts());
    assert_eq!(demand.primary_files(paths), vec![configured]);
    assert!(demand.supplemental_call_site_files(&[], &[]).is_empty());
    assert!(!plan.integration);
}

#[test]
fn include_discovered_files_overwrites_vitest_default_excludes_from_prepare() {
    let factories_root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/vitest-default-excludes/fixture/factories"),
    );
    let factories_config = no_mistakes::config::v2::load_v2_config(&factories_root, None).unwrap();
    let factories_snapshot =
        no_mistakes::codebase::ts_source::VisiblePathSnapshot::new(&factories_root);
    let factories_files = factories_snapshot
        .paths_for(&factories_root)
        .as_ref()
        .clone();
    let factories_sources = factories_snapshot.source_store_for(&factories_root);
    let mut plan = CheckFactPlan::default();

    let mut demand =
        super::prepare(&factories_root, &factories_config, &mut plan, false, false).unwrap();
    assert!(plan.vitest_default_exclude_paths.is_empty());
    assert!(!demand.needs_shared_facts());

    demand
        .include_discovered_files(
            &factories_root,
            &factories_config,
            &factories_files,
            &factories_sources,
            None,
            &mut plan,
        )
        .unwrap();
    let expected_factories = vec![
        factories_root.join("config/vitest-bad-factory.ts"),
        factories_root.join("config/vitest-good-factory.ts"),
    ];
    assert_eq!(
        plan.vitest_default_exclude_paths
            .iter()
            .cloned()
            .collect::<Vec<_>>(),
        expected_factories
    );
    assert!(demand.needs_shared_facts());
    assert_eq!(demand.primary_files(factories_files), expected_factories);

    let overlap_root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/vitest-default-excludes/fixture/overlap"),
    );
    let overlap_config = no_mistakes::config::v2::load_v2_config(&overlap_root, None).unwrap();
    let overlap_snapshot =
        no_mistakes::codebase::ts_source::VisiblePathSnapshot::new(&overlap_root);
    let overlap_files = overlap_snapshot.paths_for(&overlap_root).as_ref().clone();
    let overlap_sources = overlap_snapshot.source_store_for(&overlap_root);
    let mut overlap_plan = CheckFactPlan::default();

    let mut overlap_demand = super::prepare(
        &overlap_root,
        &overlap_config,
        &mut overlap_plan,
        false,
        false,
    )
    .unwrap();
    assert_eq!(
        overlap_plan
            .vitest_default_exclude_paths
            .iter()
            .cloned()
            .collect::<Vec<_>>(),
        vec![overlap_root.join("vitest.config.ts")]
    );
    overlap_demand
        .include_discovered_files(
            &overlap_root,
            &overlap_config,
            &overlap_files,
            &overlap_sources,
            None,
            &mut overlap_plan,
        )
        .unwrap();
    let expected_overlap = vec![
        overlap_root.join("factories/shared.ts"),
        overlap_root.join("vitest.config.ts"),
    ];
    assert_eq!(
        overlap_plan
            .vitest_default_exclude_paths
            .iter()
            .cloned()
            .collect::<Vec<_>>(),
        expected_overlap
    );
    assert_eq!(
        overlap_demand.primary_files(overlap_files),
        expected_overlap
    );
}
