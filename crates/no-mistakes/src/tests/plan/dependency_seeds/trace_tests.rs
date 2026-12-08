// no-mistakes-disable-file test-correspondence: unit tests for dependency_seeds/trace.rs under src/tests/
use super::*;
use crate::tests::configured_plan::lockfile_seeds::package_scope::scoped_importer_start_nodes;
use crate::tests::Confidence;
use no_mistakes::codebase::dependencies::graph::{GraphBuildPlan, GraphFiles, NodeId};
use no_mistakes::codebase::ts_resolver::TsConfig;
use no_mistakes::codebase::workspaces::WorkspaceMap;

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
    let mut selected_map = HashMap::new();
    let mut seeded_any_test = false;

    trace_lockfile_seed(
        LockfileSeedContext {
            graph: &graph,
            test_filter: &test_filter,
            root: &root,
            lockfile_rel: "package.json",
        },
        LockfileSeedState {
            selected_map: &mut selected_map,
            seeded_any_test: &mut seeded_any_test,
        },
        &starts[0],
    );

    assert!(seeded_any_test);
    assert_eq!(selected_map[&test_file].confidence, Confidence::High);

    selected_map.clear();
    insert_lockfile_candidate(
        &root,
        &test_file,
        "package.json",
        vec!["dep-a".into(), "package.json".into()],
        vec![EdgeKind::PackageDependency],
        &mut selected_map,
    );
    assert_eq!(selected_map[&test_file].confidence, Confidence::Low);

    insert_lockfile_candidate(
        &root,
        &test_file,
        "package.json",
        vec!["dep-a".into(), "app/src/index.test.ts".into()],
        vec![EdgeKind::Import],
        &mut selected_map,
    );
    assert_eq!(selected_map[&test_file].confidence, Confidence::High);

    insert_lockfile_candidate(
        &root,
        &test_file,
        "package.json",
        vec!["dep-a".into(), "app/src/index.test.ts".into()],
        vec![EdgeKind::Import],
        &mut selected_map,
    );
    assert_eq!(selected_map[&test_file].reasons.len(), 2);
}
