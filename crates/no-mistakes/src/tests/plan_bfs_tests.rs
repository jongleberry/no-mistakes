use super::*;
use no_mistakes::codebase::dependencies::graph::{GraphBuildPlan, GraphFiles};
use no_mistakes::codebase::ts_resolver::{normalize_path, TsConfig};

#[test]
fn a_re_export_link_counts_from_every_start_of_one_search() {
    let root = normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/test-plan/cargo-workspace-plan/reexport-partial"),
    );
    let files = [
        "Cargo.toml",
        "src/client.rs",
        "src/lib.rs",
        "src/text.rs",
        "tests/trim.rs",
        "tests/url.rs",
    ];
    let plan = GraphBuildPlan {
        rust_test_facts: true,
        rust_test_plan: true,
        ..GraphBuildPlan::default()
    };
    let graph = DepGraph::build_with_plan_files_config_and_facts(
        &root,
        &TsConfig::default(),
        plan,
        &GraphFiles::from_files(files.map(|file| root.join(file)).to_vec()),
        None,
        None,
    )
    .unwrap();
    let node = |file: &str| NodeId::file(root.join(file));
    let filter = TestFileFilter::fallback_only();
    // `tests/trim.rs` is linked to `src/lib.rs` only by its `pub use`.
    let (lib, trim) = (node("src/lib.rs"), node("tests/trim.rs"));

    let (_, alone) = bfs_path_find(&graph, &node("src/client.rs"), &filter, &root);
    assert!(alone.contains_key(&lib));
    assert!(!alone.contains_key(&trim));

    let starts = [node("src/client.rs"), lib.clone()];
    let (_, together) = bfs_path_find_from(&graph, &starts, &filter, &root);
    assert_eq!(together.get(&trim), Some(&(lib, EdgeKind::RustReexport)));
}
