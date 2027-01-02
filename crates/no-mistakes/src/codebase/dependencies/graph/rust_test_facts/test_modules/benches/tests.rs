use super::*;
use crate::codebase::dependencies::graph::rust_test_facts::{
    collect as collect_rust_facts, materialize_rust_fixture_edges, RustFixtureSeeds,
};
use crate::codebase::dependencies::graph::{from_raw_maps, DepGraph, NodeId, PathInterner};
use crate::codebase::ts_source::VisiblePathSnapshot;
use std::path::{Path, PathBuf};

fn fixture_root(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/test-plan/cargo-bench-plan")
        .join(name)
        .canonicalize()
        .unwrap()
}

fn analyze(root: &Path, defer: bool, seeds: &[PathBuf]) -> DepGraph {
    let snapshot = VisiblePathSnapshot::new(root);
    let files = snapshot.paths_for(root);
    let sources = snapshot.source_store_for(root);
    let interner = PathInterner::new();
    let (facts, edges) = collect_rust_facts(root, &files, &sources, &interner, true, defer, None);
    assert_eq!(facts.deferred_fixture_readers.is_some(), defer);
    let mut graph = from_raw_maps(root.to_path_buf(), Default::default(), Default::default());
    graph.rust_test_facts = facts;
    graph.append_canonical_edges(edges);
    if defer {
        let seeds = RustFixtureSeeds {
            nodes: seeds.iter().map(NodeId::file).collect(),
        };
        materialize_rust_fixture_edges(&mut graph, root, &files, &seeds, &sources, &interner);
    }
    graph
}

#[test]
fn unparsed_test_readers_keep_bench_files_in_scope_in_eager_and_deferred_planning() {
    for (fixture, bench, broken, is_target, is_helper) in [
        (
            "bench-unparsed-target",
            "targetparse/benches/input.rs",
            "targetparse/tests/broken.rs",
            true,
            false,
        ),
        (
            "bench-unparsed-helper",
            "helperparse/benches/input.rs",
            "helperparse/tests/helper_user/broken_helper.rs",
            false,
            true,
        ),
        (
            "bench-unparsed-inferred",
            "flattest/benches/input.rs",
            "flattest/tests/broken.rs",
            true,
            false,
        ),
        (
            "bench-unparsed-inferred",
            "nestedtest/benches/input.rs",
            "nestedtest/tests/broken/main.rs",
            true,
            false,
        ),
        (
            "bench-unparsed-inferred",
            "binparse/benches/input.rs",
            "binparse/src/bin/broken.rs",
            false,
            false,
        ),
    ] {
        let root = fixture_root(fixture);
        let bench = root.join(bench);
        let broken = root.join(broken);
        for defer in [false, true] {
            let graph = analyze(&root, defer, std::slice::from_ref(&bench));
            let facts: &RustTestFacts = &graph.rust_test_facts;
            assert!(facts.failed.contains(&broken), "{fixture} defer = {defer}");
            assert_eq!(
                facts.test_module_targets.contains_key(&broken),
                is_target,
                "{fixture} defer = {defer}"
            );
            assert_eq!(
                facts.explicit_test_helper(&broken),
                is_helper,
                "{fixture} defer = {defer}"
            );
            assert!(!facts.is_bench_only(&bench), "{fixture} defer = {defer}");
        }
    }
}

#[test]
fn uncompiled_unparsed_fixture_keeps_bench_exclusion() {
    let root = fixture_root("bench-unparsed-control");
    let bench = root.join("app/benches/input.rs");
    let uncompiled = root.join("app/fixtures/broken.rs");
    for defer in [false, true] {
        let graph = analyze(&root, defer, std::slice::from_ref(&bench));
        let facts: &RustTestFacts = &graph.rust_test_facts;
        assert!(facts.failed.contains(&uncompiled), "defer = {defer}");
        assert!(
            !facts.test_module_targets.contains_key(&uncompiled),
            "defer = {defer}"
        );
        assert!(!facts.explicit_test_helper(&uncompiled), "defer = {defer}");
        assert!(facts.is_bench_only(&bench), "defer = {defer}");
    }
}
