use no_mistakes_metrics::collect_rust_complexity;
use no_mistakes_rule_kernel::baseline::{parse_baseline_json, BaselineIndex};
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use no_mistakes_rules_quality::complexity::FileComplexityInput;
use no_mistakes_rules_quality::crap::{
    evaluate, CompiledCrapOptions, CrapRuleOptions, EvaluateRequest, LineCoverage, UnknownCoverage,
    RULE_ID,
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

/// `classify` in ceiling.rs has complexity 9; the report decides what is known about it.
fn check(
    max: u32,
    unknown_coverage: UnknownCoverage,
    coverage: &LineCoverage,
    baseline: &BaselineIndex,
) -> AnalysisDiagnostics {
    let files = [FileComplexityInput {
        file: FILE.to_owned(),
        functions: collect_rust_complexity(&fixture("ceiling.rs"), FILE).unwrap(),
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
        coverage,
        options: &options,
        baseline,
        unanalyzable: Unanalyzable::Report,
        message: None,
        includes: &|_| true,
    })
}

fn no_records(max: u32, unknown_coverage: UnknownCoverage) -> AnalysisDiagnostics {
    let baseline = BaselineIndex::build(RULE_ID, None, &[]).unwrap();
    check(
        max,
        unknown_coverage,
        &LineCoverage::new("/repository"),
        &baseline,
    )
}

#[test]
fn unknown_coverage_defaults_to_the_unanalyzable_policy() {
    let output = no_records(8, UnknownCoverage::Unanalyzable);
    assert_eq!(output.findings.len(), 1);
    assert_eq!(
        output.findings[0].message,
        "function `classify` has no usable LCOV line coverage in its source span"
    );
}

#[test]
fn complexity_mode_fails_a_function_whose_complexity_exceeds_the_ceiling() {
    let output = no_records(8, UnknownCoverage::Complexity);
    assert_eq!(output.findings.len(), 1);
    assert_eq!(output.findings[0].target.as_deref(), Some("classify"));
    assert_eq!(
        output.findings[0].message,
        "function `classify` has CRAP score 9.00 (complexity 9, unknown line coverage scored as covered), above limit 8; add tests or simplify branching"
    );
}

#[test]
fn complexity_mode_passes_a_function_within_the_ceiling() {
    let output = no_records(9, UnknownCoverage::Complexity);
    assert!(output.findings.is_empty());
    assert!(output.advisories.is_empty());
}

#[test]
fn complexity_mode_does_not_score_unusable_lcov() {
    let baseline = BaselineIndex::build(RULE_ID, None, &[]).unwrap();
    let mut coverage = LineCoverage::new("/repository");
    coverage.add_lcov(fixture("orphan-line.lcov").as_bytes());
    let output = check(8, UnknownCoverage::Complexity, &coverage, &baseline);
    assert_eq!(output.findings.len(), 1);
    assert_eq!(
        output.findings[0].message,
        "function `classify` has no usable LCOV line coverage in its source span"
    );
}

#[test]
fn complexity_mode_never_reports_a_saved_exception_as_stale() {
    let doc = parse_baseline_json(RULE_ID, &fixture("ceiling-baseline.json")).unwrap();
    let baseline = BaselineIndex::build(RULE_ID, Some(&doc), &[]).unwrap();
    let output = check(
        9,
        UnknownCoverage::Complexity,
        &LineCoverage::new("/repository"),
        &baseline,
    );
    assert!(output.findings.is_empty(), "{:#?}", output.findings);
}

#[test]
fn complexity_mode_does_not_score_reports_with_unattributable_records() {
    let baseline = BaselineIndex::build(RULE_ID, None, &[]).unwrap();
    let escaped = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/coverage/path_security.lcov"),
    )
    .unwrap();
    let mut coverage = LineCoverage::new("/repository");
    coverage.add_lcov(&escaped);
    let output = check(8, UnknownCoverage::Complexity, &coverage, &baseline);
    assert_eq!(output.findings.len(), 1);
    assert!(output.findings[0].message.contains("no usable LCOV"));
}

#[test]
fn complexity_mode_does_not_score_an_unavailable_report() {
    let baseline = BaselineIndex::build(RULE_ID, None, &[]).unwrap();
    let output = check(
        8,
        UnknownCoverage::Complexity,
        &LineCoverage::unavailable("/repository"),
        &baseline,
    );
    assert_eq!(output.findings.len(), 1);
    assert!(output.findings[0].message.contains("no usable LCOV"));
}

#[test]
fn complexity_mode_scores_a_recorded_zero_hit_function_from_its_hits() {
    let baseline = BaselineIndex::build(RULE_ID, None, &[]).unwrap();
    let mut coverage = LineCoverage::new("/repository");
    coverage.add_lcov(fixture("ceiling-zero.lcov").as_bytes());
    let output = check(30, UnknownCoverage::Complexity, &coverage, &baseline);
    assert_eq!(output.findings.len(), 1);
    assert!(output.findings[0]
        .message
        .contains("CRAP score 90.00 (complexity 9, 0.0% line coverage)"));
}

#[test]
fn complexity_mode_leaves_a_recorded_file_without_span_data_to_the_policy() {
    let baseline = BaselineIndex::build(RULE_ID, None, &[]).unwrap();
    let mut coverage = LineCoverage::new("/repository");
    coverage.add_lcov(fixture("ceiling-outside-span.lcov").as_bytes());
    let output = check(30, UnknownCoverage::Complexity, &coverage, &baseline);
    assert_eq!(output.findings.len(), 1);
    assert!(output.findings[0].message.contains("no usable LCOV"));
}

#[test]
fn usable_shard_added_after_empty_input_restores_scoring() {
    let baseline = BaselineIndex::build(RULE_ID, None, &[]).unwrap();
    let mut coverage = LineCoverage::from_lcov_inputs("/repository", [None::<&[u8]>]);
    let before = check(30, UnknownCoverage::Unanalyzable, &coverage, &baseline);
    assert_eq!(before.findings[0].target.as_deref(), Some("unanalyzable"));
    coverage.add_lcov(fixture("ceiling-zero.lcov").as_bytes());
    let after = check(30, UnknownCoverage::Unanalyzable, &coverage, &baseline);
    assert_eq!(after.findings.len(), 1);
    assert_eq!(after.findings[0].target.as_deref(), Some("classify"));
    assert!(after.findings[0].message.contains("CRAP score 90.00"));
}

#[test]
fn no_configured_shards_preserves_explicit_complexity_fallback() {
    let baseline = BaselineIndex::build(RULE_ID, None, &[]).unwrap();
    let coverage =
        LineCoverage::from_lcov_inputs("/repository", std::iter::empty::<Option<&[u8]>>());
    let result = check(8, UnknownCoverage::Complexity, &coverage, &baseline);
    assert_eq!(result.findings.len(), 1);
    assert_eq!(result.findings[0].target.as_deref(), Some("classify"));
}

#[test]
fn readable_empty_shard_preserves_complexity_fallback() {
    let file = "fixtures/metrics/crap/fallback.rs";
    let files = [FileComplexityInput {
        file: file.to_owned(),
        functions: collect_rust_complexity(&fixture("fallback.rs"), file).unwrap(),
        unanalyzable: Vec::new(),
    }];
    let coverage = LineCoverage::from_lcov_inputs("/repository", [Some(fixture("no-lines.lcov"))]);
    let baseline = BaselineIndex::build(RULE_ID, None, &[]).unwrap();
    for max in [1, 2] {
        let options = CompiledCrapOptions::compile(CrapRuleOptions {
            max: Some(max),
            lcov_files: vec!["fixtures/metrics/crap/no-lines.lcov".to_owned()],
            unknown_coverage: UnknownCoverage::Complexity,
            ..Default::default()
        })
        .unwrap();
        for policy in [
            Unanalyzable::Report,
            Unanalyzable::Advise,
            Unanalyzable::Ignore,
        ] {
            let output = evaluate(EvaluateRequest {
                files: &files,
                coverage: &coverage,
                options: &options,
                baseline: &baseline,
                unanalyzable: policy,
                message: None,
                includes: &|_| true,
            });
            assert!(output.advisories.is_empty());
            if max == 1 {
                assert_eq!(output.findings.len(), 1);
                assert_eq!(output.findings[0].target.as_deref(), Some("over_limit"));
            } else {
                assert!(output.findings.is_empty());
            }
        }
    }
}
