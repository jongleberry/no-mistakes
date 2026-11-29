use no_mistakes_metrics::collect_rust_complexity;
use no_mistakes_rule_kernel::baseline::{parse_baseline_json, BaselineIndex};
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rules_quality::complexity::FileComplexityInput;
use no_mistakes_rules_quality::crap::{
    evaluate, CompiledCrapOptions, CrapRuleOptions, EvaluateRequest, LineCoverage, RULE_ID,
};
use std::path::Path;

fn fixture(name: &str) -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/metrics/crap")
            .join(name),
    )
    .unwrap()
}

#[test]
fn scores_prepared_spans_against_merged_lcov_lines() {
    let file = "fixtures/metrics/crap/functions.rs";
    let functions = collect_rust_complexity(&fixture("functions.rs"), file).unwrap();
    let mut coverage = LineCoverage::new("/repository");
    for path in ["first.lcov", "second.lcov"] {
        coverage.add_lcov(fixture(path).as_bytes());
    }
    let options = CompiledCrapOptions::compile(CrapRuleOptions {
        max: Some(2),
        ..CrapRuleOptions::default()
    })
    .unwrap();
    let baseline = BaselineIndex::build(RULE_ID, None, &[]).unwrap();
    let result = evaluate(EvaluateRequest {
        files: &[FileComplexityInput {
            file: file.to_owned(),
            functions,
            unanalyzable: None,
        }],
        coverage: &coverage,
        options: &options,
        baseline: &baseline,
        unanalyzable: Unanalyzable::Report,
        message: None,
        includes: &|_| true,
    });
    let messages = result
        .findings
        .iter()
        .map(|finding| finding.message.as_str())
        .collect::<Vec<_>>();
    insta::assert_snapshot!("scores", messages.join("\n"));
}

#[test]
fn exact_score_ceiling_does_not_report_a_floating_point_overage() {
    let file = "fixtures/metrics/crap/ceiling.rs";
    let functions = collect_rust_complexity(&fixture("ceiling.rs"), file).unwrap();
    assert_eq!(functions[0].complexity, 9);
    let files = [FileComplexityInput {
        file: file.to_owned(),
        functions,
        unanalyzable: None,
    }];
    let mut coverage = LineCoverage::new("/repository");
    coverage.add_lcov(fixture("ceiling.lcov").as_bytes());
    let baseline = BaselineIndex::build(RULE_ID, None, &[]).unwrap();
    let findings_at = |max, baseline: &BaselineIndex| {
        let options = CompiledCrapOptions::compile(CrapRuleOptions {
            max: Some(max),
            ..Default::default()
        })
        .unwrap();
        evaluate(EvaluateRequest {
            files: &files,
            coverage: &coverage,
            options: &options,
            baseline,
            unanalyzable: Unanalyzable::Report,
            message: None,
            includes: &|_| true,
        })
        .findings
    };
    assert!(findings_at(33, &baseline).is_empty());
    assert_eq!(findings_at(32, &baseline).len(), 1);
    let doc = parse_baseline_json(RULE_ID, &fixture("ceiling-baseline.json")).unwrap();
    let saved = BaselineIndex::build(RULE_ID, Some(&doc), &[]).unwrap();
    let findings = findings_at(33, &saved);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].target.as_deref(), Some("stale-baseline"));
}
