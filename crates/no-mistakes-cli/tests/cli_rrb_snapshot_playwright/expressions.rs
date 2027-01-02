use super::{assert_saved_fixture, c};

#[test]
fn flow_expressions_and_defaults() {
    let dir = "playwright-test-flow/expressions";
    assert_saved_fixture(
        "playwright_test_flow_expressions",
        &[c("expressions", dir, ".no-mistakes.yml")],
    );
}

#[test]
fn flow_expressions_edges() {
    let dir = "playwright-test-flow/expressions-edges";
    assert_saved_fixture(
        "playwright_test_flow_expressions_edges",
        &[c("edges", dir, ".no-mistakes.yml")],
    );
}

#[test]
fn flow_expressions_safety() {
    let dir = "playwright-test-flow/expressions-safety";
    assert_saved_fixture(
        "playwright_test_flow_expressions_safety",
        &[c("safety", dir, ".no-mistakes.yml")],
    );
}

#[test]
fn flow_optional_chain_hops() {
    let dir = "playwright-test-flow/optional-chain-hops";
    assert_saved_fixture(
        "playwright_test_flow_optional_chain_hops",
        &[c("optional_chain_hops", dir, ".no-mistakes.yml")],
    );
}
