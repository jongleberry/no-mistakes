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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Outcome {
    failed: bool,
    test_target: bool,
    test_helper: bool,
    product: bool,
    bench_only: bool,
}

const TARGET_READER: Outcome = Outcome {
    failed: true,
    test_target: true,
    test_helper: false,
    product: false,
    bench_only: false,
};

const HELPER_READER: Outcome = Outcome {
    test_target: false,
    test_helper: true,
    ..TARGET_READER
};

const TEST_BUILD_READER: Outcome = Outcome {
    test_target: false,
    test_helper: false,
    ..TARGET_READER
};

const PRODUCT_READER: Outcome = Outcome {
    test_target: false,
    product: true,
    ..TARGET_READER
};

const BENCH_ONLY: Outcome = Outcome {
    failed: true,
    test_target: false,
    test_helper: false,
    product: false,
    bench_only: true,
};

fn outcome(fixture: &str, seed: &str, bench: &str, broken: &str, defer: bool) -> Outcome {
    let root = fixture_root(fixture);
    let seed = root.join(seed);
    let bench = root.join(bench);
    let broken = root.join(broken);
    let graph = analyze(&root, defer, std::slice::from_ref(&seed));
    let facts: &RustTestFacts = &graph.rust_test_facts;
    Outcome {
        failed: facts.failed.contains(&broken),
        test_target: facts.test_module_targets.contains_key(&broken),
        test_helper: facts.explicit_test_helper(&broken),
        product: facts.compiled.product.contains(&broken),
        bench_only: facts.is_bench_only(&bench),
    }
}

fn assert_outcome(fixture: &str, bench: &str, broken: &str, expected: Outcome) {
    for defer in [false, true] {
        assert_eq!(
            outcome(fixture, bench, bench, broken, defer),
            expected,
            "{fixture} defer = {defer}"
        );
    }
}

fn assert_outcome_for_changes(
    fixture: &str,
    source: &str,
    bench: &str,
    broken: &str,
    expected: Outcome,
) {
    for changed in [source, bench] {
        for defer in [false, true] {
            assert_eq!(
                outcome(fixture, changed, bench, broken, defer),
                expected,
                "{fixture} changed = {changed} defer = {defer}"
            );
        }
    }
}

#[test]
fn unparsed_declared_test_target_keeps_bench_files_in_scope() {
    assert_outcome(
        "bench-unparsed-target",
        "targetparse/benches/input.rs",
        "targetparse/tests/broken.rs",
        TARGET_READER,
    );
}

#[test]
fn unparsed_test_helper_keeps_bench_files_in_scope() {
    assert_outcome(
        "bench-unparsed-helper",
        "helperparse/benches/input.rs",
        "helperparse/tests/helper_user/broken_helper.rs",
        HELPER_READER,
    );
}

#[test]
fn unparsed_discovered_flat_test_keeps_bench_files_in_scope() {
    assert_outcome(
        "bench-unparsed-inferred-flat",
        "flattest/benches/input.rs",
        "flattest/tests/broken.rs",
        TARGET_READER,
    );
}

#[test]
fn unparsed_discovered_nested_test_keeps_bench_files_in_scope() {
    assert_outcome(
        "bench-unparsed-inferred-nested",
        "nestedtest/benches/input.rs",
        "nestedtest/tests/broken/main.rs",
        TARGET_READER,
    );
}

#[test]
fn unparsed_discovered_binary_keeps_bench_files_in_scope() {
    assert_outcome(
        "bench-unparsed-inferred-binary",
        "binparse/benches/input.rs",
        "binparse/src/bin/broken.rs",
        PRODUCT_READER,
    );
}

#[test]
fn unparsed_cfg_test_module_keeps_bench_files_in_scope() {
    assert_outcome(
        "bench-unparsed-test-mod",
        "modparse/benches/input.rs",
        "modparse/src/broken_tests.rs",
        TARGET_READER,
    );
}

#[test]
fn unparsed_cfg_test_include_keeps_bench_files_in_scope() {
    assert_outcome(
        "bench-unparsed-test-include",
        "includeparse/benches/input.rs",
        "includeparse/src/broken_include.rs",
        TEST_BUILD_READER,
    );
}

#[test]
fn unparsed_nested_cfg_test_include_keeps_bench_files_in_scope() {
    assert_outcome(
        "bench-unparsed-test-include-nested",
        "nestedparse/benches/input.rs",
        "nestedparse/src/broken_nested.rs",
        TEST_BUILD_READER,
    );
}

#[test]
fn unparsed_cfg_test_expression_include_keeps_bench_files_in_scope() {
    assert_outcome_for_changes(
        "bench-unparsed-test-expr-include",
        "exprparse/src/lib.rs",
        "exprparse/benches/input.rs",
        "exprparse/src/external_fragment.rs",
        TEST_BUILD_READER,
    );
}

#[test]
fn unparsed_inline_cfg_test_expression_include_keeps_bench_files_in_scope() {
    assert_outcome_for_changes(
        "bench-unparsed-test-expr-include",
        "exprparse/src/lib.rs",
        "exprparse/benches/input.rs",
        "exprparse/src/inline_fragment.rs",
        TEST_BUILD_READER,
    );
}

#[test]
fn parsed_cfg_test_include_helper_stays_out_of_test_targets() {
    let root = fixture_root("bench-unparsed-test-include-nested");
    let bench = root.join("nestedparse/benches/input.rs");
    for defer in [false, true] {
        let graph = analyze(&root, defer, std::slice::from_ref(&bench));
        assert!(
            !graph
                .rust_test_facts
                .test_module_targets
                .contains_key(&root.join("nestedparse/src/helper.rs")),
            "defer = {defer}"
        );
    }
}

#[test]
fn unparsed_tested_bench_helper_keeps_bench_files_in_scope() {
    assert_outcome(
        "bench-unparsed-tested-bench-helper",
        "benchhelper/benches/input.rs",
        "benchhelper/benches/tested/broken_helper.rs",
        TEST_BUILD_READER,
    );
}

#[test]
fn unparsed_tested_example_helper_keeps_bench_files_in_scope() {
    assert_outcome(
        "bench-unparsed-tested-example-helper",
        "examplehelper/benches/input.rs",
        "examplehelper/examples/tested/broken_helper.rs",
        TEST_BUILD_READER,
    );
}

#[test]
fn uncompiled_unparsed_fixture_keeps_bench_exclusion() {
    assert_outcome(
        "bench-unparsed-control",
        "app/benches/input.rs",
        "app/fixtures/broken.rs",
        BENCH_ONLY,
    );
}

#[test]
fn unparsed_cfg_test_module_under_non_test_bench_keeps_bench_exclusion() {
    assert_outcome(
        "bench-unparsed-bench-test-mod",
        "benchparse/benches/input.rs",
        "benchparse/benches/input/broken_tests.rs",
        BENCH_ONLY,
    );
}
