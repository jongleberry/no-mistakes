use no_mistakes_metrics::collect_rust_complexity;
use no_mistakes_rule_kernel::baseline::BaselineIndex;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rules_quality::complexity::FileComplexityInput;
use no_mistakes_rules_quality::coverage_patch::{
    CoveragePatchRuleOptions, PatchCoverage, RULE_ID as PATCH_RULE_ID, TARGET,
};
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

fn patch_options(min: u32) -> CoveragePatchRuleOptions {
    CoveragePatchRuleOptions {
        min,
        ..Default::default()
    }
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
        .measure(
            "src/shared.ts",
            &merged_lines,
            &BTreeSet::new(),
            &baseline,
            |_| false,
        )
        .unwrap();
    let passing = patch_options(100).evaluate(&[merged], None, None);
    assert!(passing.is_empty(), "{passing:#?}");

    let partial_lines = BTreeSet::from([5, 6, 7, 8]);
    let partial = coverage
        .measure(
            "src/foo.mts",
            &partial_lines,
            &BTreeSet::new(),
            &baseline,
            |_| false,
        )
        .unwrap();
    let findings = patch_options(80).evaluate(&[partial], None, None);
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].rule, PATCH_RULE_ID);
    assert_eq!(findings[0].file, "src/foo.mts");
    assert_eq!(findings[0].line, 8);
    assert_eq!(findings[0].uncovered_lines, [8]);
    assert!(findings[0].message.starts_with("test line 8: "));
    assert_eq!(findings[0].target.as_deref(), Some(TARGET));
}

#[test]
fn patch_coverage_lists_every_uncovered_line_as_compact_ranges() {
    let mut coverage = PatchCoverage::new("/repository");
    assert!(coverage
        .add_lcov(&repo_file("fixtures/coverage/patch_ranges.lcov"))
        .is_empty());
    let baseline = BaselineIndex::build(PATCH_RULE_ID, None, &[]).unwrap();
    let changed = BTreeSet::from([1, 2, 3, 4, 5, 6, 7, 8, 9, 11]);
    let measured = coverage
        .measure(
            "src/ranges.ts",
            &changed,
            &BTreeSet::new(),
            &baseline,
            |_| false,
        )
        .unwrap();
    let files = [measured];
    let findings = patch_options(100).evaluate(&files, None, None);
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].line, 1);
    assert_eq!(findings[0].uncovered_lines, [1, 2, 3, 5, 7, 8, 11]);
    assert_eq!(
        findings[0].message,
        "test lines 1-3, 5, 7-8, 11: 2/9 instrumented changed lines are covered; at least 100% required"
    );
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

#[test]
fn patch_coverage_excuses_only_uncovered_lines_and_keeps_covered_ones_counted() {
    let mut coverage = PatchCoverage::new("/repository");
    assert!(coverage
        .add_lcov(&repo_file("fixtures/coverage/patch_ranges.lcov"))
        .is_empty());
    let baseline = BaselineIndex::build(PATCH_RULE_ID, None, &[]).unwrap();
    let changed = BTreeSet::from([4, 5, 7, 8]);
    let excused = |line: u32| matches!(line, 4 | 5 | 7);
    let measured = coverage
        .measure(
            "src/ranges.ts",
            &changed,
            &BTreeSet::new(),
            &baseline,
            excused,
        )
        .unwrap();
    let files = [measured];
    let findings = patch_options(50).evaluate(&files, None, None);
    let lines: Vec<_> = findings.iter().map(|finding| finding.line).collect();
    assert_eq!(lines, [5, 7], "{findings:#?}");
    let failing = patch_options(51).evaluate(&files, None, None);
    let lines: Vec<_> = failing.iter().map(|finding| finding.line).collect();
    assert_eq!(lines, [5, 7, 8], "{failing:#?}");
    assert_eq!(failing[2].uncovered_lines, [8]);
}

#[test]
fn patch_coverage_strip_prefixes_validates_and_matches_nested_ci_records() {
    let valid = CoveragePatchRuleOptions {
        base: "HEAD".to_owned(),
        lcov_files: vec!["coverage.lcov".to_owned()],
        min: 80,
        strip_prefixes: vec![
            "candidate-clients".to_owned(),
            "/ci/custom-workspace".to_owned(),
            "file:///ci/url-workspace".to_owned(),
        ],
        ..Default::default()
    }
    .validate()
    .unwrap();
    assert_eq!(
        valid.strip_prefixes,
        vec![
            "candidate-clients".to_owned(),
            "/ci/custom-workspace".to_owned(),
            "file:///ci/url-workspace".to_owned(),
        ]
    );

    for bad_prefix in ["", "   ", "../escape", "bad\nprefix"] {
        let err = CoveragePatchRuleOptions {
            base: "HEAD".to_owned(),
            lcov_files: vec!["coverage.lcov".to_owned()],
            min: 80,
            strip_prefixes: vec![bad_prefix.to_owned()],
            ..Default::default()
        }
        .validate()
        .unwrap_err()
        .to_string();
        assert!(
            err.contains("options.stripPrefixes"),
            "{bad_prefix:?}: {err}"
        );
    }

    let mut coverage = PatchCoverage::with_strip_prefixes("/repository", &valid.strip_prefixes);
    let diagnostics =
        coverage.add_lcov(&repo_file("fixtures/coverage/patch_contract/prefixes.lcov"));
    assert!(diagnostics.is_empty(), "{diagnostics:#?}");

    let baseline = BaselineIndex::build(PATCH_RULE_ID, None, &[]).unwrap();
    let changed = BTreeSet::from([3]);
    for file in ["dotnet-clients/src/Foo.cs", "dotnet-clients/src/Url.cs"] {
        let measured = coverage
            .measure(file, &changed, &BTreeSet::new(), &baseline, |_| false)
            .unwrap();
        assert!(valid.evaluate(&[measured], None, None).is_empty());
    }
    let missed = coverage
        .measure(
            "dotnet-clients/src/Bar.cs",
            &changed,
            &BTreeSet::new(),
            &baseline,
            |_| false,
        )
        .unwrap();
    let uncovered = valid.evaluate(&[missed], None, None);
    assert_eq!(uncovered.len(), 1);
    assert_eq!(uncovered[0].target.as_deref(), Some(TARGET));
    assert_eq!(uncovered[0].uncovered_lines, [3]);
}

#[test]
fn patch_coverage_lcov_files_validates_globs_and_rejects_invalid_patterns() {
    let valid = CoveragePatchRuleOptions {
        base: "HEAD".to_owned(),
        lcov_files: vec![
            "./.tmp-lcov/*.info".to_owned(),
            "coverage/**/lcov.info".to_owned(),
            "coverage/{shard-1,shard-2}/lcov.info".to_owned(),
        ],
        min: 90,
        ..Default::default()
    }
    .validate()
    .unwrap();
    assert_eq!(
        valid.lcov_files,
        vec![
            ".tmp-lcov/*.info".to_owned(),
            "coverage/**/lcov.info".to_owned(),
            "coverage/{shard-1,shard-2}/lcov.info".to_owned(),
        ]
    );

    for bad_glob in [
        "coverage/[unclosed.info",
        "../coverage/*.info",
        "/abs/*.info",
        "coverage\\*.info",
    ] {
        let err = CoveragePatchRuleOptions {
            base: "HEAD".to_owned(),
            lcov_files: vec![bad_glob.to_owned()],
            min: 90,
            ..Default::default()
        }
        .validate()
        .unwrap_err()
        .to_string();
        assert!(err.contains("options.lcovFiles"), "{bad_glob:?}: {err}");
    }
}

#[test]
fn patch_coverage_retains_per_shard_omissions_and_reconciles_lines() {
    let single = BTreeSet::from([4, 5]);
    let mut one_shard = PatchCoverage::new("/repository");
    assert!(one_shard
        .add_lcov(&repo_file(
            "fixtures/coverage/patch_contract/page_primary.lcov"
        ))
        .is_empty());
    assert!(one_shard
        .shards_omitting_zero_lines("src/page.mts", &single)
        .is_empty());

    let mut coverage = PatchCoverage::new("/repository");
    assert!(coverage
        .add_lcov(&repo_file(
            "fixtures/coverage/patch_contract/page_omission.lcov"
        ))
        .is_empty());
    assert!(coverage
        .add_lcov(&repo_file(
            "fixtures/coverage/patch_contract/page_zero.lcov"
        ))
        .is_empty());

    let added = BTreeSet::from([4, 5, 6]);
    let candidates = coverage.shards_omitting_zero_lines("src/page.mts", &added);
    let omitting_4 = candidates
        .get(&4)
        .expect("line 4 should have omitting shard");
    assert_eq!(omitting_4.len(), 1);
    assert_eq!(omitting_4[0].get(&5), Some(&2));
    assert!(!candidates.contains_key(&5));
    assert!(!candidates.contains_key(&6));

    let mut inactive_omission = PatchCoverage::new("/repository");
    assert!(inactive_omission
        .add_lcov(&repo_file(
            "fixtures/coverage/patch_contract/inactive_primary.lcov"
        ))
        .is_empty());
    assert!(inactive_omission
        .add_lcov(&repo_file(
            "fixtures/coverage/patch_contract/inactive_omission.lcov"
        ))
        .is_empty());
    assert!(inactive_omission
        .shards_omitting_zero_lines("src/page.mts", &single)
        .is_empty());

    let baseline = BaselineIndex::build(PATCH_RULE_ID, None, &[]).unwrap();
    let reconciled = BTreeSet::from([4]);
    let excused_called = std::cell::Cell::new(false);
    let added = BTreeSet::from([4, 5]);
    let page = coverage
        .measure("src/page.mts", &added, &reconciled, &baseline, |_| {
            excused_called.set(true);
            true
        })
        .unwrap();
    let pass = patch_options(95).evaluate(&[page], None, None);
    assert!(pass.is_empty(), "{pass:#?}");
    assert!(!excused_called.get());
}

#[test]
fn patch_coverage_head_and_ignore_whitespace_eol_validate_and_default() {
    let defaults: CoveragePatchRuleOptions =
        serde_json::from_str(r#"{"base":"HEAD~1","lcovFiles":["coverage.lcov"],"min":95}"#)
            .unwrap();
    let defaults = defaults.validate().unwrap();
    assert_eq!(defaults.head, None);
    assert!(!defaults.ignore_whitespace_eol);

    let configured: CoveragePatchRuleOptions = serde_json::from_str(
        r#"{"base":"HEAD~2","head":"HEAD~1","ignoreWhitespaceEol":true,"lcovFiles":["coverage.lcov"],"min":95}"#,
    )
    .unwrap();
    let configured = configured.validate().unwrap();
    assert_eq!(configured.head.as_deref(), Some("HEAD~1"));
    assert!(configured.ignore_whitespace_eol);

    for bad_head in ["", "   "] {
        let err = CoveragePatchRuleOptions {
            base: "HEAD~1".to_owned(),
            head: Some(bad_head.to_owned()),
            ignore_whitespace_eol: false,
            lcov_files: vec!["coverage.lcov".to_owned()],
            min: 95,
            ..Default::default()
        }
        .validate()
        .unwrap_err()
        .to_string();
        assert!(err.contains("options.head"), "{bad_head:?}: {err}");
    }
}
