use super::*;
use no_mistakes_core::codebase::dependencies::graph::{GraphBuildPlan, GraphFiles, NodeId};
use no_mistakes_core::codebase::ts_resolver::TsConfig;
use no_mistakes_core::codebase::workspaces::WorkspaceMap;
use no_mistakes_core::tests::configured_plan::lockfile_seeds::package_scope::scoped_importer_start_nodes;
use no_mistakes_core::tests::Confidence;

#[test]
fn trace_lockfile_seed_handles_direct_test_start_confidence_upgrade_and_dedup() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let test_file = root.join("app").join("src").join("index.test.ts");
    let graph = DepGraph::build_with_plan_files_config_and_facts(
        &root,
        &TsConfig::default(),
        GraphBuildPlan::default(),
        &GraphFiles::from_files(Vec::new()),
        None,
        None,
    )
    .unwrap();
    let test_filter = TestFileFilter::fallback_only();
    let starts = scoped_importer_start_nodes(
        &graph,
        &NodeId::file(test_file.clone()),
        &[],
        &WorkspaceMap::default(),
    );
    let mut reasons = PackageReasons::default();
    let mut selected_map = trace_lockfile_seed(
        &mut reasons,
        LockfileSeedContext {
            graph: &graph,
            test_filter: &test_filter,
            root: &root,
            lockfile_rel: "package.json",
        },
        &starts[0],
    );

    assert_eq!(selected_map[&test_file].confidence, Confidence::High);

    selected_map.clear();
    insert_lockfile_candidate(
        &mut reasons,
        &root,
        &test_file,
        "package.json",
        vec!["dep-a".to_owned().into(), "package.json".to_owned().into()],
        vec![EdgeKind::PackageDependency],
        &mut selected_map,
    );
    assert_eq!(selected_map[&test_file].confidence, Confidence::Low);

    insert_lockfile_candidate(
        &mut reasons,
        &root,
        &test_file,
        "package.json",
        vec![
            "dep-a".to_owned().into(),
            "app/src/index.test.ts".to_owned().into(),
        ],
        vec![EdgeKind::Import],
        &mut selected_map,
    );
    assert_eq!(selected_map[&test_file].confidence, Confidence::High);

    insert_lockfile_candidate(
        &mut reasons,
        &root,
        &test_file,
        "package.json",
        vec![
            "dep-a".to_owned().into(),
            "app/src/index.test.ts".to_owned().into(),
        ],
        vec![EdgeKind::Import],
        &mut selected_map,
    );
    selected_map
        .get_mut(&test_file)
        .unwrap()
        .dedup_reasons_from(0);
    assert_eq!(selected_map[&test_file].reasons.len(), 2);
}
