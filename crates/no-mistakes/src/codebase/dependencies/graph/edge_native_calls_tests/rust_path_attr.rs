use super::super::GraphBuildPlan;
use super::{build_native_graph, fixture_dir, has_call_edge, rel, sites_in_caller};

#[test]
fn non_root_path_attr_resolves_from_declaring_folder() {
    let root = fixture_dir("rust-path-attr");
    let parser = rel(&root, "src/parser.rs");
    let parser_tests = rel(&root, "src/parser_tests.rs");
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );

    assert!(
        has_call_edge(&graph, &parser_tests, "runs_helper", &parser, "helper"),
        "expected edge from runs_helper to helper"
    );
    let sites = sites_in_caller(&graph, &parser_tests, "runs_helper");
    let site = sites
        .iter()
        .find(|site| site.source_callee == "helper")
        .expect("helper call site");
    assert!(!site.has_unknown_target());
}

#[test]
fn inline_mod_path_attr_in_non_root_file_keeps_working() {
    let root = fixture_dir("rust-path-attr");
    let parser = rel(&root, "src/parser.rs");
    let inline_tests = rel(&root, "src/parser/inner/inline_tests.rs");
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );

    assert!(
        has_call_edge(
            &graph,
            &inline_tests,
            "runs_inner_helper",
            &parser,
            "inner::inner_helper",
        ),
        "expected edge from runs_inner_helper to inner::inner_helper"
    );
}
