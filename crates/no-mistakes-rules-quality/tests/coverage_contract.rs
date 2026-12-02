use no_mistakes_metrics::collect_rust_complexity;
use no_mistakes_rule_kernel::baseline::BaselineIndex;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rules_quality::complexity::FileComplexityInput;
use no_mistakes_rules_quality::coverage_patch::{PatchCoverage, RULE_ID as PATCH_RULE_ID, TARGET};
use no_mistakes_rules_quality::crap::{
    evaluate, CompiledCrapOptions, CrapRuleOptions, EvaluateRequest, LineCoverage,
    RULE_ID as CRAP_RULE_ID,
};
use std::collections::BTreeSet;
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
fn patch_coverage_merges_saved_lcov_shards_and_reports_missed_lines() {
    let mut coverage = PatchCoverage::new("/repository");
    for fixture in [
        "fixtures/coverage/merge_shards/shard_a.lcov",
        "fixtures/coverage/merge_shards/shard_b.lcov",
        "fixtures/coverage/standard_records.lcov",
    ] {
        assert!(
            coverage.add_lcov(&repo_file(fixture)).is_empty(),
            "{fixture}"
        );
    }
    let diagnostics = coverage.add_lcov(&repo_file("fixtures/coverage/invalid_utf8.lcov"));
    assert_eq!(diagnostics.len(), 1);
    assert!(diagnostics[0].record_path.is_some());

    let baseline = BaselineIndex::build(PATCH_RULE_ID, None, &[]).unwrap();
    let merged_lines = BTreeSet::from([1, 2, 3]);
    let merged = coverage
        .evaluate("src/shared.ts", &merged_lines, 100, &baseline, None)
        .unwrap();
    assert!(merged.is_empty(), "{merged:#?}");

    let partial_lines = BTreeSet::from([5, 6, 7, 8]);
    let findings = coverage
        .evaluate("src/foo.mts", &partial_lines, 80, &baseline, None)
        .unwrap();
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].rule, PATCH_RULE_ID);
    assert_eq!(findings[0].file, "src/foo.mts");
    assert_eq!(findings[0].line, 8);
    assert_eq!(findings[0].target.as_deref(), Some(TARGET));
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
