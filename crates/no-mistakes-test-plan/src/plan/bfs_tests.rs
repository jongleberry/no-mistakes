use super::*;
use no_mistakes_core::codebase::dependencies::graph::{GraphBuildPlan, GraphFiles};
use no_mistakes_core::codebase::ts_resolver::{normalize_path, TsConfig};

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

#[test]
fn prefixed_search_resumes_when_all_starts_are_weaker_edges() {
    let root = normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/tests-plan-lockfile/pnpm-shared-dep-reasons/initial"),
    );
    let files = [
        "packages/app/src/lazy.ts",
        "packages/app/src/lazy-only.test.ts",
        "packages/app/src/h3.ts",
    ];
    let plan = GraphBuildPlan {
        imports: true,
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
    let pkg = NodeId::module("@fixture/kit/sub-c".to_string());
    let lazy = NodeId::file(root.join("packages/app/src/lazy.ts"));
    let h3 = NodeId::file(root.join("packages/app/src/h3.ts"));
    let test = NodeId::file(root.join("packages/app/src/lazy-only.test.ts"));
    let prefixed = [
        (pkg.clone(), lazy.clone(), EdgeKind::DynamicImport),
        (pkg.clone(), h3, EdgeKind::DynamicImport),
    ];
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    let filter = TestFileFilter::new(&root, &config);
    let (hits, parents) = bfs_path_find_prefixed(&graph, &prefixed, &filter, &root);
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(hits[0].0, test);
    assert_eq!(hits[0].1, vec![EdgeKind::DynamicImport, EdgeKind::Import]);
    assert_eq!(parents.get(&lazy), Some(&(pkg, EdgeKind::DynamicImport)));
}
