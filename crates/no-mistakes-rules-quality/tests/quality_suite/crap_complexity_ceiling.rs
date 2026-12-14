use crate::CRAP_RULE_ID as RULE_ID;
use no_mistakes_metrics::collect_rust_complexity;
use no_mistakes_rule_kernel::baseline::BaselineIndex;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use no_mistakes_rules_quality::complexity::FileComplexityInput;
use no_mistakes_rules_quality::crap::{
    evaluate, parse_crap_baseline_json, CompiledCrapOptions, CrapRuleOptions, EvaluateRequest,
    LineCoverage,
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
    options.complexity_ceilings = parse_crap_baseline_json(&fixture(ceilings))
        .unwrap()
        .ceilings;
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

#[test]
fn a_non_positive_max_complexity_is_rejected() {
    let error = parse_crap_baseline_json(&fixture("ceiling-complexity-zero.json"))
        .err()
        .expect("maxComplexity 0 must be rejected");
    assert!(format!("{error:#}").contains("invalid baseline contents"));
}

#[test]
fn another_rules_baseline_rejects_max_complexity() {
    let error = no_mistakes_rule_kernel::baseline::parse_baseline_json(
        "complexity",
        &fixture("ceiling-complexity-9.json"),
    )
    .unwrap_err();
    assert!(format!("{error:#}").contains("invalid baseline contents"));
}
