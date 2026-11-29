use no_mistakes_metrics::collect_rust_complexity;
use no_mistakes_rule_kernel::baseline::BaselineIndex;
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
