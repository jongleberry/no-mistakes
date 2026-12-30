use no_mistakes_metrics::collect_rust_complexity;
use no_mistakes_rule_kernel::baseline::BaselineIndex;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rules_quality::complexity::FileComplexityInput;
use no_mistakes_rules_quality::crap::{
    evaluate, CompiledCrapOptions, CrapRuleOptions, EvaluateRequest, LineCoverage,
    RULE_ID as CRAP_RULE_ID,
};
use std::path::Path;

fn repo_file(relative: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(relative),
    )
    .unwrap()
}

#[test]
fn crap_line_coverage_consumes_saved_lcov_and_rejects_orphan_records() {
    let file = "fixtures/metrics/crap/ceiling.rs";
    let source = String::from_utf8(repo_file(file)).unwrap();
    let functions = collect_rust_complexity(&source, file).unwrap();
    let files = [FileComplexityInput {
        file: file.to_owned(),
        functions,
        unanalyzable: Vec::new(),
    }];
    let options = CompiledCrapOptions::compile(CrapRuleOptions {
        max: Some(32),
        ..Default::default()
    })
    .unwrap();
    let baseline = BaselineIndex::build(CRAP_RULE_ID, None, &[]).unwrap();

    let mut coverage = LineCoverage::new("/repository");
    coverage.add_lcov(&repo_file("fixtures/metrics/crap/ceiling.lcov"));
    let scored = evaluate(EvaluateRequest {
        files: &files,
        coverage: &coverage,
        options: &options,
        baseline: &baseline,
        unanalyzable: Unanalyzable::Advise,
        message: None,
        includes: &|_| true,
    });
    assert_eq!(scored.findings.len(), 1, "{:#?}", scored.findings);
    assert!(scored.advisories.is_empty(), "{:#?}", scored.advisories);

    coverage.add_lcov(&repo_file("fixtures/coverage/orphan_records.lcov"));
    let degraded = evaluate(EvaluateRequest {
        files: &files,
        coverage: &coverage,
        options: &options,
        baseline: &baseline,
        unanalyzable: Unanalyzable::Advise,
        message: None,
        includes: &|_| true,
    });
    assert!(degraded.findings.is_empty(), "{:#?}", degraded.findings);
    assert_eq!(degraded.advisories.len(), 1, "{:#?}", degraded.advisories);
}

#[test]
fn crap_line_coverage_keeps_valid_records_around_invalid_utf8_record() {
    let mut coverage = LineCoverage::new("/repository");
    coverage.add_lcov(&repo_file("fixtures/coverage/invalid_utf8.lcov"));
    let options = CompiledCrapOptions::compile(CrapRuleOptions {
        max: Some(1),
        ..Default::default()
    })
    .unwrap();
    let baseline = BaselineIndex::build(CRAP_RULE_ID, None, &[]).unwrap();
    let files = [FileComplexityInput {
        file: "src/before.ts".to_owned(),
        functions: vec![no_mistakes_metrics::FunctionComplexity {
            alternate_lines: [None; 2],
            file: "src/before.ts".to_owned(),
            name: "before".to_owned(),
            start_line: 1,
            end_line: 2,
            complexity: 2,
        }],
        unanalyzable: Vec::new(),
    }];
    let output = evaluate(EvaluateRequest {
        files: &files,
        coverage: &coverage,
        options: &options,
        baseline: &baseline,
        unanalyzable: Unanalyzable::Report,
        message: None,
        includes: &|_| true,
    });
    assert_eq!(output.findings.len(), 1, "{:#?}", output.findings);
    assert_eq!(output.findings[0].target.as_deref(), Some("before"));
    assert!(output.findings[0].message.contains("100.0% line coverage"));
}
