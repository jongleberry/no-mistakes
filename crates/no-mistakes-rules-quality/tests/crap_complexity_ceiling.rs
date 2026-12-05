use no_mistakes_metrics::collect_rust_complexity;
use no_mistakes_rule_kernel::baseline::{parse_baseline_json, BaselineIndex};
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use no_mistakes_rules_quality::complexity::FileComplexityInput;
use no_mistakes_rules_quality::crap::{
    evaluate, CompiledCrapOptions, CrapRuleOptions, EvaluateRequest, LineCoverage, RULE_ID,
};
use std::path::Path;

const FILE: &str = "fixtures/metrics/crap/ceiling.rs";

fn fixture(name: &str) -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/metrics/crap")
            .join(name),
    )
    .unwrap()
}

/// `classify` has complexity 9. The CRAP baseline allows a generous score, so only
/// the saved complexity ceiling and the coverage decide the result.
fn check(ceilings: &str, lcov: &str) -> AnalysisDiagnostics {
    let files = [FileComplexityInput {
        file: FILE.to_owned(),
        functions: collect_rust_complexity(&fixture("ceiling.rs"), FILE).unwrap(),
        unanalyzable: Vec::new(),
    }];
    let mut options = CompiledCrapOptions::compile(CrapRuleOptions {
        max: Some(1000),
        ..Default::default()
    })
    .unwrap();
    let doc = parse_baseline_json(RULE_ID, &fixture(ceilings)).unwrap();
    options.complexity_ceilings = BaselineIndex::build(RULE_ID, Some(&doc), &[]).unwrap();
    let mut coverage = LineCoverage::new("/repository");
    coverage.add_lcov(fixture(lcov).as_bytes());
    let baseline = BaselineIndex::build(RULE_ID, None, &[]).unwrap();
    evaluate(EvaluateRequest {
        files: &files,
        coverage: &coverage,
        options: &options,
        baseline: &baseline,
        unanalyzable: Unanalyzable::Report,
        message: None,
        includes: &|_| true,
    })
}

#[test]
fn complexity_above_its_saved_ceiling_fails_at_full_coverage() {
    let output = check("ceiling-complexity-8.json", "ceiling-full.lcov");
    assert_eq!(output.findings.len(), 1, "{:#?}", output.findings);
    assert_eq!(output.findings[0].target.as_deref(), Some("classify"));
    assert_eq!(
        output.findings[0].message,
        "function `classify` has complexity 9, above its saved complexity ceiling 8; simplify branching or split it"
    );
}

#[test]
fn unchanged_complexity_passes_at_partial_coverage() {
    let output = check("ceiling-complexity-9.json", "ceiling.lcov");
    assert!(output.findings.is_empty(), "{:#?}", output.findings);
}

#[test]
fn complexity_above_its_saved_ceiling_fails_with_no_coverage_record() {
    let output = check("ceiling-complexity-8.json", "ceiling-outside-span.lcov");
    assert!(output
        .findings
        .iter()
        .any(|finding| finding.message.contains("saved complexity ceiling 8")));
}

fn check_paired(ceilings: &str, baseline: &str) -> AnalysisDiagnostics {
    check_with_baseline(ceilings, Some(baseline))
}

fn check_with_baseline(ceilings: &str, baseline: Option<&str>) -> AnalysisDiagnostics {
    let files = [FileComplexityInput {
        file: FILE.to_owned(),
        functions: collect_rust_complexity(&fixture("ceiling.rs"), FILE).unwrap(),
        unanalyzable: Vec::new(),
    }];
    let mut options = CompiledCrapOptions::compile(CrapRuleOptions {
        max: Some(5),
        max_complexity_file: Some("ceilings.json".to_owned()),
        baseline_file: baseline.map(|_| "baseline.json".to_owned()),
        ..Default::default()
    })
    .unwrap();
    let doc = parse_baseline_json(RULE_ID, &fixture(ceilings)).unwrap();
    options.complexity_ceilings = BaselineIndex::build(RULE_ID, Some(&doc), &[]).unwrap();
    let mut coverage = LineCoverage::new("/repository");
    coverage.add_lcov(fixture("ceiling-full.lcov").as_bytes());
    let saved = baseline.map(|name| parse_baseline_json(RULE_ID, &fixture(name)).unwrap());
    let baseline = BaselineIndex::build(RULE_ID, saved.as_ref(), &[]).unwrap();
    evaluate(EvaluateRequest {
        files: &files,
        coverage: &coverage,
        options: &options,
        baseline: &baseline,
        unanalyzable: Unanalyzable::Report,
        message: None,
        includes: &|_| true,
    })
}

#[test]
fn a_baseline_entry_with_a_matching_ceiling_reports_nothing() {
    let output = check_paired("ceiling-complexity-9.json", "ceiling-baseline.json");
    assert!(output.findings.is_empty(), "{:#?}", output.findings);
}

#[test]
fn a_ceiling_file_without_a_baseline_file_is_valid_on_its_own() {
    let output = check_with_baseline("ceiling-complexity-9.json", None);
    assert!(
        output
            .findings
            .iter()
            .all(|finding| finding.target.as_deref() != Some("unpaired-ceiling")),
        "{:#?}",
        output.findings
    );
    assert!(output
        .findings
        .iter()
        .all(|finding| !finding.message.contains("saved complexity")));
}

#[test]
fn a_baseline_entry_without_a_ceiling_is_reported() {
    let output = check_paired("empty-ceilings.json", "ceiling-baseline.json");
    assert_eq!(output.findings.len(), 1, "{:#?}", output.findings);
    assert_eq!(output.findings[0].file, "ceilings.json");
    assert!(output.findings[0].message.contains(
        "baseline entry for `classify` in `fixtures/metrics/crap/ceiling.rs` has no complexity ceiling"
    ));
}

#[test]
fn a_ceiling_without_a_baseline_entry_is_reported_as_stale() {
    let output = check_paired("ceiling-complexity-9.json", "other-baseline.json");
    assert!(output.findings.iter().any(|finding| {
        finding
            .message
            .contains("complexity ceiling for `classify`")
            && finding
                .message
                .ends_with("has no baseline entry; remove it")
    }));
}
