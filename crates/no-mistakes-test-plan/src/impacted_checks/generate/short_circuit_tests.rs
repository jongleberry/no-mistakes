use super::prepare::prepare_impacted_checks;
use super::tests::request;
use super::{generate_impacted_checks, generate_impacted_checks_with_stats};
use std::path::PathBuf;

fn test_cases() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/impacted-checks")
}

fn fixture_root() -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &test_cases().join("generic-short-circuit"),
    )
}

fn expected(name: &str) -> serde_json::Value {
    let path = test_cases()
        .join("generic-short-circuit.expected")
        .join(format!("{name}.json"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

const SHORT_CIRCUIT: [&str; 3] = ["src/lint/rule.ts", "ignored/skip.ts", "scripts/entry.ts"];

fn assert_parity(files: &[&str], generic_only: bool, name: &str) {
    let mut args = request(fixture_root(), None, files);
    args.generic_only = generic_only;
    let report = generate_impacted_checks(&args).unwrap();
    assert_eq!(serde_json::to_value(&report).unwrap(), expected(name));
}

#[test]
fn all_short_circuit_files_do_not_prepare_the_graph() {
    for generic_only in [true, false] {
        let mut args = request(fixture_root(), None, &SHORT_CIRCUIT);
        args.generic_only = generic_only;
        let prepared = prepare_impacted_checks(&args).unwrap();
        assert!(prepared.prepared_request().is_none(), "{generic_only}");
        let (_, stats) = generate_impacted_checks_with_stats(&args).unwrap();
        assert_eq!(stats.graph_builds, 0);
    }
}

#[test]
fn traversal_file_prepares_the_graph_and_selects_the_same_checks() {
    let mut args = request(fixture_root(), None, &["src/helper.ts"]);
    args.generic_only = true;
    let prepared = prepare_impacted_checks(&args).unwrap();
    assert!(prepared.prepared_request().is_some());
    let (_, stats) = generate_impacted_checks_with_stats(&args).unwrap();
    assert_eq!(stats.graph_builds, 1);
    assert_parity(&["src/helper.ts"], true, "traversal");
}

#[test]
fn invalid_explicit_tsconfig_fails_even_when_every_file_short_circuits() {
    for tsconfig in ["missing.json", "invalid-tsconfig.json"] {
        let error_for = |files: &[&str]| {
            let mut args = request(fixture_root(), None, files);
            args.generic_only = true;
            args.tsconfig = Some(PathBuf::from(tsconfig));
            generate_impacted_checks(&args).unwrap_err().to_string()
        };
        let short_circuit = error_for(&SHORT_CIRCUIT);
        assert!(
            short_circuit.contains("loading tsconfig"),
            "{short_circuit}"
        );
        // A traversal file takes the unchanged `finish` path.
        assert_eq!(short_circuit, error_for(&["src/helper.ts"]));
    }
}

#[test]
fn unparseable_root_tsconfig_still_falls_back_without_an_explicit_one() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &test_cases().join("generic-short-circuit-bad-root-tsconfig"),
    );
    let mut args = request(root, None, &["src/lint/rule.ts"]);
    args.generic_only = true;
    let report = generate_impacted_checks(&args).unwrap();
    assert_eq!(
        serde_json::to_value(&report).unwrap(),
        expected("bad-root-tsconfig")
    );
}

#[test]
fn configured_playwright_rules_do_not_change_short_circuit_output() {
    let config = fixture_root().join("playwright.no-mistakes.yml");
    let mut args = request(fixture_root(), Some(config), &SHORT_CIRCUIT);
    args.generic_only = true;
    let report = generate_impacted_checks(&args).unwrap();
    assert_eq!(
        serde_json::to_value(&report).unwrap(),
        expected("short-circuit")
    );
}

#[test]
fn json_output_matches_the_eager_finish_baseline() {
    assert_parity(&SHORT_CIRCUIT, true, "short-circuit");
    assert_parity(&SHORT_CIRCUIT, false, "short-circuit-no-flag");
    assert_parity(&["src/unrelated.ts"], true, "no-match");
}
