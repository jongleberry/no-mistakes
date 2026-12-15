use crate::playwright::test_support::fixture_path;
use crate::playwright::{report_json, PlaywrightReportKind, PlaywrightReportOptions};
use std::path::PathBuf;

fn report_options(root: PathBuf) -> PlaywrightReportOptions {
    PlaywrightReportOptions {
        root,
        config: None,
        playwright_config: Vec::new(),
        project: None,
        app: None,
        files: Vec::new(),
        assert_conditional_tests: false,
        allow_skipped_tests: false,
        assert_unique_test_ids: false,
        assert_unique_html_ids: false,
    }
}

fn parser_count_fixture() -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/parser-count/playwright"),
    )
}

fn assert_parser_count_fixture_parsed_once(
    root: &std::path::Path,
    counts: &std::collections::HashMap<PathBuf, usize>,
) {
    let expected = [
        root.join("app/Widget.tsx"),
        root.join("app/page.tsx"),
        root.join("playwright.config.ts"),
        root.join("playwright.helper.ts"),
        root.join("tests/home.spec.ts"),
    ];
    assert_eq!(counts.len(), expected.len(), "{counts:?}");
    assert!(counts.values().all(|count| *count == 1), "{counts:?}");
    for file in expected {
        assert_eq!(counts.get(&file), Some(&1), "{counts:?}");
    }
}

#[test]
fn standalone_playwright_report_parses_each_source_file_once() {
    let source = parser_count_fixture();
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();

    crate::ast::begin_parse_count(&root);
    let output = report_json(PlaywrightReportKind::Check, report_options(root.clone())).unwrap();
    let counts = crate::ast::finish_parse_count(&root);
    let report: serde_json::Value = serde_json::from_str(&output).unwrap();

    assert_eq!(report["summary"]["totalRoutes"], 1);
    assert_eq!(report["summary"]["uncoveredRoutes"], 0);
    assert_parser_count_fixture_parsed_once(&root, &counts);
}

#[test]
fn standalone_playwright_report_releases_cached_asts_before_serialization_returns() {
    let source = parser_count_fixture();
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();

    crate::ast::with_request_parse_cache(|| {
        let output =
            report_json(PlaywrightReportKind::Check, report_options(root.clone())).unwrap();

        assert!(!output.is_empty());
        assert_eq!(crate::ast::tests::request_parse_cache_len(), 0);
    });
}

include!("output_report_tests.rs");
