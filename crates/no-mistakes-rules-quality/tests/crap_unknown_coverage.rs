use no_mistakes_metrics::collect_rust_complexity;
use no_mistakes_rule_kernel::baseline::BaselineIndex;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use no_mistakes_rules_quality::complexity::FileComplexityInput;
use no_mistakes_rules_quality::crap::{
    evaluate, CompiledCrapOptions, CrapRuleOptions, EvaluateRequest, LineCoverage, UnknownCoverage,
    RULE_ID,
};
use std::path::Path;

const FILE: &str = "fixtures/metrics/crap/ceiling.rs";

/// `classify` in ceiling.rs has complexity 9 and no LCOV record in this test.
fn check(max: u32, unknown_coverage: UnknownCoverage) -> AnalysisDiagnostics {
    let source = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/metrics/crap/ceiling.rs"),
    )
    .unwrap();
    let files = [FileComplexityInput {
        file: FILE.to_owned(),
        functions: collect_rust_complexity(&source, FILE).unwrap(),
        unanalyzable: Vec::new(),
    }];
    let options = CompiledCrapOptions::compile(CrapRuleOptions {
        max: Some(max),
        unknown_coverage,
        ..Default::default()
    })
    .unwrap();
    evaluate(EvaluateRequest {
        files: &files,
        coverage: &LineCoverage::new("/repository"),
        options: &options,
        baseline: &BaselineIndex::build(RULE_ID, None, &[]).unwrap(),
        unanalyzable: Unanalyzable::Report,
        message: None,
        includes: &|_| true,
    })
}

#[test]
fn unknown_coverage_defaults_to_the_unanalyzable_policy() {
    let output = check(8, UnknownCoverage::Unanalyzable);
    assert_eq!(output.findings.len(), 1);
    assert_eq!(
        output.findings[0].message,
        "function `classify` has no usable LCOV line coverage in its source span"
    );
}

#[test]
fn complexity_mode_fails_a_function_whose_complexity_exceeds_the_ceiling() {
    let output = check(8, UnknownCoverage::Complexity);
    assert_eq!(output.findings.len(), 1);
    assert_eq!(output.findings[0].target.as_deref(), Some("classify"));
    assert_eq!(
        output.findings[0].message,
        "function `classify` has CRAP score 9.00 (complexity 9, unknown line coverage scored as covered), above limit 8; add tests or simplify branching"
    );
}

#[test]
fn complexity_mode_passes_a_function_within_the_ceiling() {
    let output = check(9, UnknownCoverage::Complexity);
    assert!(output.findings.is_empty());
    assert!(output.advisories.is_empty());
}
