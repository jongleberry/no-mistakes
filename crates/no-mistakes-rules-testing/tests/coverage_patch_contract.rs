use no_mistakes_rule_kernel::baseline::BaselineIndex;
use no_mistakes_rules_testing::coverage_patch::{
    evaluate, measure, shards_omitting_zero_lines, CoveragePatchRuleOptions, LcovProviderMode,
    PatchCoverage, RULE_ID as PATCH_RULE_ID, TARGET,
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
    let merged = measure(
        &coverage,
        "src/shared.ts",
        &merged_lines,
        &BTreeSet::new(),
        &baseline,
        |_| false,
    )
    .unwrap();
    let passing = evaluate(&patch_options(100), &[merged], None, None).0;
    assert!(passing.is_empty(), "{passing:#?}");

    let partial_lines = BTreeSet::from([5, 6, 7, 8]);
    let partial = measure(
        &coverage,
        "src/foo.mts",
        &partial_lines,
        &BTreeSet::new(),
        &baseline,
        |_| false,
    )
    .unwrap();
    let findings = evaluate(&patch_options(80), &[partial], None, None).0;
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
        .add_lcov(include_bytes!("fixtures/coverage_patch/patch_ranges.lcov"))
        .is_empty());
    let baseline = BaselineIndex::build(PATCH_RULE_ID, None, &[]).unwrap();
    let changed = BTreeSet::from([1, 2, 3, 4, 5, 6, 7, 8, 9, 11]);
    let measured = measure(
        &coverage,
        "src/ranges.ts",
        &changed,
        &BTreeSet::new(),
        &baseline,
        |_| false,
    )
    .unwrap();
    let files = [measured];
    let findings = evaluate(&patch_options(100), &files, None, None).0;
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].line, 1);
    assert_eq!(findings[0].uncovered_lines, [1, 2, 3, 5, 7, 8, 11]);
    assert_eq!(
        findings[0].message,
        "test lines 1-3, 5, 7-8, 11: 2/9 instrumented changed lines are covered; at least 100% required"
    );
}

#[test]
fn patch_coverage_excuses_only_uncovered_lines_and_keeps_covered_ones_counted() {
    let mut coverage = PatchCoverage::new("/repository");
    assert!(coverage
        .add_lcov(include_bytes!("fixtures/coverage_patch/patch_ranges.lcov"))
        .is_empty());
    let baseline = BaselineIndex::build(PATCH_RULE_ID, None, &[]).unwrap();
    let changed = BTreeSet::from([4, 5, 7, 8]);
    let excused = |line: u32| matches!(line, 4 | 5 | 7);
    let measured = measure(
        &coverage,
        "src/ranges.ts",
        &changed,
        &BTreeSet::new(),
        &baseline,
        excused,
    )
    .unwrap();
    let files = [measured];
    let findings = evaluate(&patch_options(50), &files, None, None).0;
    let lines: Vec<_> = findings.iter().map(|finding| finding.line).collect();
    assert_eq!(lines, [5, 7], "{findings:#?}");
    let failing = evaluate(&patch_options(51), &files, None, None).0;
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
    let diagnostics = coverage.add_lcov(include_bytes!(
        "fixtures/coverage_patch/patch_contract/prefixes.lcov"
    ));
    assert!(diagnostics.is_empty(), "{diagnostics:#?}");

    let baseline = BaselineIndex::build(PATCH_RULE_ID, None, &[]).unwrap();
    let changed = BTreeSet::from([3]);
    for file in ["dotnet-clients/src/Foo.cs", "dotnet-clients/src/Url.cs"] {
        let measured = measure(
            &coverage,
            file,
            &changed,
            &BTreeSet::new(),
            &baseline,
            |_| false,
        )
        .unwrap();
        assert!(evaluate(&valid, &[measured], None, None).0.is_empty());
    }
    let missed = measure(
        &coverage,
        "dotnet-clients/src/Bar.cs",
        &changed,
        &BTreeSet::new(),
        &baseline,
        |_| false,
    )
    .unwrap();
    let uncovered = evaluate(&valid, &[missed], None, None).0;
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
        .add_lcov(include_bytes!(
            "fixtures/coverage_patch/patch_contract/page_primary.lcov"
        ))
        .is_empty());
    assert!(shards_omitting_zero_lines(&one_shard, "src/page.mts", &single).is_empty());

    let mut coverage = PatchCoverage::new("/repository");
    assert!(coverage
        .add_lcov(include_bytes!(
            "fixtures/coverage_patch/patch_contract/page_omission.lcov"
        ))
        .is_empty());
    assert!(coverage
        .add_lcov(include_bytes!(
            "fixtures/coverage_patch/patch_contract/page_zero.lcov"
        ))
        .is_empty());

    let added = BTreeSet::from([4, 5, 6]);
    let candidates = shards_omitting_zero_lines(&coverage, "src/page.mts", &added);
    let omitting_4 = candidates
        .get(&4)
        .expect("line 4 should have omitting shard");
    assert_eq!(omitting_4.len(), 1);
    assert_eq!(omitting_4[0].get(&5), Some(&2));
    assert!(!candidates.contains_key(&5));
    assert!(!candidates.contains_key(&6));

    let mut inactive_omission = PatchCoverage::new("/repository");
    assert!(inactive_omission
        .add_lcov(include_bytes!(
            "fixtures/coverage_patch/patch_contract/inactive_primary.lcov"
        ))
        .is_empty());
    assert!(inactive_omission
        .add_lcov(include_bytes!(
            "fixtures/coverage_patch/patch_contract/inactive_omission.lcov"
        ))
        .is_empty());
    assert!(shards_omitting_zero_lines(&inactive_omission, "src/page.mts", &single).is_empty());

    let baseline = BaselineIndex::build(PATCH_RULE_ID, None, &[]).unwrap();
    let reconciled = BTreeSet::from([4]);
    let excused_called = std::cell::Cell::new(false);
    let added = BTreeSet::from([4, 5]);
    let page = measure(
        &coverage,
        "src/page.mts",
        &added,
        &reconciled,
        &baseline,
        |_| {
            excused_called.set(true);
            true
        },
    )
    .unwrap();
    let pass = evaluate(&patch_options(95), &[page], None, None).0;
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
    assert!(!defaults.require_records);

    let configured: CoveragePatchRuleOptions = serde_json::from_str(
        r#"{"base":"HEAD~2","head":"HEAD~1","ignoreWhitespaceEol":true,"lcovFiles":["coverage.lcov"],"requireRecords":true,"min":95}"#,
    )
    .unwrap();
    let configured = configured.validate().unwrap();
    assert_eq!(configured.head.as_deref(), Some("HEAD~1"));
    assert!(configured.ignore_whitespace_eol);
    assert!(configured.require_records);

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

#[test]
fn patch_coverage_lcov_provider_mode_defaults_and_validates() {
    let defaults: CoveragePatchRuleOptions =
        serde_json::from_str(r#"{"base":"HEAD~1","lcovFiles":["coverage.lcov"],"min":95}"#)
            .unwrap();
    assert_eq!(
        defaults.validate().unwrap().lcov_provider_mode,
        LcovProviderMode::PreserveHits
    );

    let preserve: CoveragePatchRuleOptions = serde_json::from_str(
        r#"{"base":"HEAD~1","lcovFiles":["coverage.lcov"],"lcovProviderMode":"preserve-hits","min":95}"#,
    )
    .unwrap();
    assert_eq!(
        preserve.validate().unwrap().lcov_provider_mode,
        LcovProviderMode::PreserveHits
    );

    let executable: CoveragePatchRuleOptions = serde_json::from_str(
        r#"{"base":"HEAD~1","lcovFiles":["coverage.lcov"],"lcovProviderMode":"executable-lines","min":95}"#,
    )
    .unwrap();
    assert_eq!(
        executable.validate().unwrap().lcov_provider_mode,
        LcovProviderMode::ExecutableLines
    );

    let err = serde_json::from_str::<CoveragePatchRuleOptions>(
        r#"{"base":"HEAD~1","lcovFiles":["coverage.lcov"],"lcovProviderMode":"bogus","min":95}"#,
    )
    .unwrap_err()
    .to_string();
    assert!(err.contains("unknown variant `bogus`"), "{err}");
    assert!(err.contains("preserve-hits"), "{err}");
    assert!(err.contains("executable-lines"), "{err}");
}
