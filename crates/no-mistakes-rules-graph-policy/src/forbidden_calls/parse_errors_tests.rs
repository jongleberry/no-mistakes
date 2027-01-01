use super::tests::options;
use no_mistakes_core::codebase::rules::run_check;
use std::path::PathBuf;

fn malformed_root() -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &no_mistakes_core::test_support::rule_fixture_root(super::RULE_ID)
            .with_file_name("malformed-roots")
            .join("fixture"),
    )
}

fn malformed_graph() -> (
    PathBuf,
    no_mistakes_core::codebase::dependencies::graph::DepGraph,
) {
    let root = malformed_root();
    let tsconfig = no_mistakes_core::codebase::ts_resolver::TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        ..Default::default()
    };
    let graph = no_mistakes_core::codebase::dependencies::graph::DepGraph::build_with_plan(
        &root,
        &tsconfig,
        no_mistakes_core::codebase::dependencies::graph::GraphBuildPlan {
            calls: true,
            imports: true,
            ..Default::default()
        },
    )
    .unwrap();
    (root, graph)
}

fn findings(case: &str) -> anyhow::Result<Vec<no_mistakes_rule_kernel::finding::RuleFinding>> {
    run_check(
        &malformed_root(),
        Some(&super::tests::forbidden_calls_case(case)),
        None,
    )
}

#[test]
fn expand_fails_closed_for_a_malformed_file_root() {
    crate::tests::ensure_installed();
    let (root, graph) = malformed_graph();
    let error = super::tests::expand_roots(
        &root,
        &options("roots: [{ file: src/broken.mts }]\ntargets: [{ global: setTimeout }]"),
        &graph,
        &[],
    )
    .unwrap_err();
    let message = error.to_string();
    assert!(message.contains("src/broken.mts"), "{message}");
    assert!(message.contains("syntax error: "), "{message}");
    assert!(!message.contains("no callable source"), "{message}");
}

#[test]
fn expand_accepts_a_valid_root_when_unrelated_files_are_malformed() {
    crate::tests::ensure_installed();
    let (root, graph) = malformed_graph();
    let nodes = super::tests::expand_roots(
        &root,
        &options("roots: [{ file: src/entry.mts }]\ntargets: [{ global: setTimeout }]"),
        &graph,
        &[],
    )
    .expect("unrelated parse errors must stay optional");
    assert!(!nodes.is_empty());
}

#[test]
fn malformed_file_root_fails_closed_with_a_parse_diagnostic() {
    crate::tests::ensure_installed();
    let error = findings("malformed-file-root").unwrap_err();
    let message = error.to_string();
    assert!(message.contains("src/broken.mts"), "{message}");
    assert!(message.contains("syntax error: "), "{message}");
    assert!(!message.contains("no callable source"), "{message}");
}

#[test]
fn malformed_function_root_fails_closed_before_empty_expansion() {
    crate::tests::ensure_installed();
    let error = findings("malformed-function-root").unwrap_err();
    assert!(error.to_string().contains("syntax error: "), "{error:#}");
}

#[test]
fn malformed_vitest_root_file_fails_closed() {
    crate::tests::ensure_installed();
    let error = findings("vitest-named-unit").unwrap_err();
    let message = error.to_string();
    assert!(message.contains("src/unit/broken.test.mts"), "{message}");
    assert!(message.contains("syntax error: "), "{message}");
}
