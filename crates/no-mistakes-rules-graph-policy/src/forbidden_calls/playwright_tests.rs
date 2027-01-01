use super::tests::{call_graph, expand_roots, options};
use no_mistakes_core::codebase::rules::run_check;
use std::path::PathBuf;

fn fixture_root() -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &no_mistakes_core::test_support::rule_fixture_root(super::RULE_ID)
            .with_file_name("playwright-collection")
            .join("fixture"),
    )
}

fn fixture_findings(
    case: &str,
) -> anyhow::Result<Vec<no_mistakes_rule_kernel::finding::RuleFinding>> {
    run_check(
        &fixture_root(),
        Some(&super::tests::forbidden_calls_case(case)),
        None,
    )
}

#[test]
fn playwright_roots_require_a_catalog() {
    crate::tests::ensure_installed();
    let (root, graph) = call_graph();
    let files = vec![root.join("src/entry.mts")];
    let playwright = options("roots: [{ playwright: true }]\ntargets: [{ global: setTimeout }]");
    let error = expand_roots(&root, &playwright, &graph, &files).unwrap_err();
    assert!(error
        .to_string()
        .contains("require a prepared Playwright project catalog"));
}

#[test]
fn playwright_roots_still_reject_unknown_names() {
    crate::tests::ensure_installed();
    let error = fixture_findings("playwright-unknown-project").unwrap_err();

    assert!(
        error.to_string().contains("names an unknown project"),
        "{error:#}"
    );
}

#[test]
fn playwright_root_errors_when_no_files_match() {
    crate::tests::ensure_installed();
    // Point `configs` at a missing file so runner discovery is skipped, then use
    // an explicit include that matches nothing. A missing config alone is an I/O
    // error, not the empty-collection diagnostic.
    let error = fixture_findings("playwright-no-files").unwrap_err();

    assert!(
        error
            .to_string()
            .contains("Playwright root matched no files"),
        "{error:#}"
    );
}
