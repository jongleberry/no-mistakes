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
            unanalyzable: Vec::new(),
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
        unanalyzable: Vec::new(),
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

#[test]
fn stale_baseline_is_decided_once_for_all_occurrences_of_a_symbol() {
    let file = "fixtures/metrics/crap/repeated.rs";
    let doc = parse_baseline_json(RULE_ID, &fixture("repeated-baseline.json")).unwrap();
    let mut functions = collect_rust_complexity(&fixture("repeated.rs"), file).unwrap();
    assert_eq!(functions.len(), 2);
    for function in &mut functions {
        function.name.clone_from(&doc.entries[0].symbol);
    }
    let files = [FileComplexityInput {
        file: file.to_owned(),
        functions,
        unanalyzable: Vec::new(),
    }];
    let mut coverage = LineCoverage::new("/repository");
    coverage.add_lcov(fixture("repeated.lcov").as_bytes());
    let baseline = BaselineIndex::build(RULE_ID, Some(&doc), &[]).unwrap();
    let findings_at = |max| {
        let options = CompiledCrapOptions::compile(CrapRuleOptions {
            max: Some(max),
            baseline_file: Some("repeated-baseline.json".to_owned()),
            ..Default::default()
        })
        .unwrap();
        evaluate(EvaluateRequest {
            files: &files,
            coverage: &coverage,
            options: &options,
            baseline: &baseline,
            unanalyzable: Unanalyzable::Report,
            message: None,
            includes: &|_| true,
        })
        .findings
    };
    assert!(findings_at(2).is_empty());
    let stale = findings_at(6);
    assert_eq!(stale.len(), 1);
    assert_eq!(stale[0].target.as_deref(), Some("stale-baseline"));
    assert_eq!(
        (stale[0].file.as_str(), stale[0].line),
        ("repeated-baseline.json", 1)
    );
}

#[test]
fn reports_a_missing_symbol_only_in_a_fully_analyzed_file() {
    use no_mistakes_rules_quality::crap::CrapScope;
    let file = "fixtures/metrics/crap/repeated.rs";
    let functions = collect_rust_complexity(&fixture("repeated.rs"), file).unwrap();
    let files = [FileComplexityInput {
        file: file.to_owned(),
        functions,
        unanalyzable: Vec::new(),
    }];
    let doc = parse_baseline_json(RULE_ID, &fixture("missing-baseline.json")).unwrap();
    let baseline = BaselineIndex::build(RULE_ID, Some(&doc), &[]).unwrap();
    let coverage = LineCoverage::new("/repository");
    let evaluate_scope = |scope| {
        let options = CompiledCrapOptions::compile(CrapRuleOptions {
            scope,
            baseline_file: Some("missing-baseline.json".to_owned()),
            ..Default::default()
        })
        .unwrap();
        evaluate(EvaluateRequest {
            files: &files,
            coverage: &coverage,
            options: &options,
            baseline: &baseline,
            unanalyzable: Unanalyzable::Report,
            message: None,
            includes: &|_| false,
        })
        .findings
    };
    assert!(evaluate_scope(CrapScope::Diff {
        base: "HEAD".to_owned()
    })
    .is_empty());
    let findings = evaluate_scope(CrapScope::Project);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, "missing-baseline.json");
    assert_eq!(findings[0].line, 1);
    assert_eq!(findings[0].target.as_deref(), Some("stale-baseline"));
    insta::assert_snapshot!("missing_baseline_symbol", findings[0].message);
}

#[test]
fn orphan_lcov_data_makes_otherwise_valid_coverage_unusable() {
    let file = "fixtures/metrics/crap/ceiling.rs";
    let functions = collect_rust_complexity(&fixture("ceiling.rs"), file).unwrap();
    let files = [FileComplexityInput {
        file: file.to_owned(),
        functions,
        unanalyzable: Vec::new(),
    }];
    let options = CompiledCrapOptions::compile(CrapRuleOptions {
        max: Some(33),
        ..Default::default()
    })
    .unwrap();
    let baseline = BaselineIndex::build(RULE_ID, None, &[]).unwrap();
    let check = |coverage: &LineCoverage| {
        evaluate(EvaluateRequest {
            files: &files,
            coverage,
            options: &options,
            baseline: &baseline,
            unanalyzable: Unanalyzable::Advise,
            message: None,
            includes: &|_| true,
        })
    };
    let mut coverage = LineCoverage::new("/repository");
    coverage.add_lcov(fixture("ceiling.lcov").as_bytes());
    let valid = check(&coverage);
    assert!(valid.findings.is_empty());
    assert!(valid.advisories.is_empty());

    coverage.add_lcov(fixture("orphan-line.lcov").as_bytes());
    let invalid = check(&coverage);
    assert!(invalid.findings.is_empty());
    assert_eq!(invalid.advisories.len(), 1);
    assert_eq!(invalid.advisories[0].file, file);
    insta::assert_snapshot!("orphan_lcov_data", invalid.advisories[0].message);
}

#[test]
fn tied_occurrences_report_the_entry_to_remove_once() {
    let file = "fixtures/metrics/crap/tied.rs";
    let document = parse_baseline_json(RULE_ID, &fixture("tied-baseline.json")).unwrap();
    let mut functions = collect_rust_complexity(&fixture("tied.rs"), file).unwrap();
    assert_eq!(functions.len(), 2);
    for function in &mut functions {
        function.name.clone_from(&document.entries[0].symbol);
    }
    let options = CompiledCrapOptions::compile(CrapRuleOptions {
        baseline_file: Some("tied-baseline.json".to_owned()),
        exceptions: document.entries.clone(),
        ..Default::default()
    })
    .unwrap();
    let inline = BaselineIndex::build(RULE_ID, None, &document.entries).unwrap();
    let saved = BaselineIndex::build(RULE_ID, Some(&document), &[]).unwrap();
    let mut coverage = LineCoverage::new("/repository");
    coverage.add_lcov(fixture("tied.lcov").as_bytes());
    for _ in 0..2 {
        for (baseline, expected) in [
            (&inline, (".no-mistakes.yml", 1)),
            (&saved, ("tied-baseline.json", 1)),
        ] {
            let result = evaluate(EvaluateRequest {
                files: &[FileComplexityInput {
                    file: file.to_owned(),
                    functions: functions.clone(),
                    unanalyzable: Vec::new(),
                }],
                coverage: &coverage,
                options: &options,
                baseline,
                unanalyzable: Unanalyzable::Report,
                message: None,
                includes: &|_| true,
            });
            assert_eq!(result.findings.len(), 1);
            let finding = &result.findings[0];
            assert_eq!((finding.file.as_str(), finding.line), expected);
            assert_eq!(finding.target.as_deref(), Some("stale-baseline"));
        }
        functions.reverse();
    }
}

#[test]
fn attributed_lcov_diagnostics_leave_other_files_scorable() {
    let inputs = [
        ("fixtures/metrics/crap/ceiling.rs", "ceiling.rs"),
        ("fixtures/metrics/crap/tied.rs", "tied.rs"),
    ]
    .map(|(file, source)| FileComplexityInput {
        file: file.to_owned(),
        functions: collect_rust_complexity(&fixture(source), file).unwrap(),
        unanalyzable: Vec::new(),
    });
    let mut coverage = LineCoverage::new("/repository");
    for shard in ["ceiling.lcov", "tied.lcov", "attributed-malformed.lcov"] {
        coverage.add_lcov(fixture(shard).as_bytes());
    }
    let options = CompiledCrapOptions::compile(CrapRuleOptions {
        max: Some(1),
        ..Default::default()
    })
    .unwrap();
    let baseline = BaselineIndex::build(RULE_ID, None, &[]).unwrap();
    let result = evaluate(EvaluateRequest {
        files: &inputs,
        coverage: &coverage,
        options: &options,
        baseline: &baseline,
        unanalyzable: Unanalyzable::Advise,
        message: None,
        includes: &|_| true,
    });
    assert!(result.findings.is_empty());
    assert_eq!(result.advisories.len(), 1);
    assert_eq!(
        result.advisories[0].file,
        "fixtures/metrics/crap/ceiling.rs"
    );
}

#[test]
fn diff_does_not_expire_a_baseline_needed_by_an_unchanged_sibling() {
    let file = "fixtures/metrics/crap/diff-shared.rs";
    let functions = collect_rust_complexity(&fixture("diff-shared.rs"), file).unwrap();
    let doc = parse_baseline_json(RULE_ID, &fixture("diff-shared-baseline.json")).unwrap();
    assert_eq!(
        functions
            .iter()
            .filter(|function| function.name == doc.entries[0].symbol)
            .count(),
        2
    );
    let baseline = BaselineIndex::build(RULE_ID, Some(&doc), &[]).unwrap();
    let mut coverage = LineCoverage::new("/repository");
    coverage.add_lcov(fixture("diff-shared.lcov").as_bytes());
    let files = [FileComplexityInput {
        file: file.to_owned(),
        functions,
        unanalyzable: Vec::new(),
    }];

    let evaluate_at = |files: &[FileComplexityInput], max, include_both| {
        let options = CompiledCrapOptions::compile(CrapRuleOptions {
            max: Some(max),
            baseline_file: Some("diff-shared-baseline.json".to_owned()),
            scope: no_mistakes_rules_quality::crap::CrapScope::Diff {
                base: "HEAD".to_owned(),
            },
            ..Default::default()
        })
        .unwrap();
        evaluate(EvaluateRequest {
            files,
            coverage: &coverage,
            options: &options,
            baseline: &baseline,
            unanalyzable: Unanalyzable::Report,
            message: None,
            includes: &|function| {
                function.start_line == 5 || (include_both && function.start_line == 3)
            },
        })
        .findings
    };
    let active = evaluate_at(&files, 2, false);
    assert!(active.is_empty(), "{active:#?}");
    let stale = evaluate_at(&files, 6, true);
    assert_eq!(stale.len(), 1, "{stale:#?}");
    assert_eq!(stale[0].target.as_deref(), Some("stale-baseline"));
    assert_eq!(
        (stale[0].file.as_str(), stale[0].line),
        ("diff-shared-baseline.json", 1)
    );
    insta::assert_snapshot!("diff_shared_baseline", stale[0].message);
    let mut incomplete = files;
    let mut failure = stale[0].clone();
    failure.target = Some("unanalyzable".to_owned());
    incomplete[0].unanalyzable = vec![failure];
    let findings = evaluate_at(&incomplete, 6, true);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].target.as_deref(), Some("unanalyzable"));
}

#[test]
fn preserves_same_line_opaque_macro_findings_with_custom_message() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/complexity/fixture/rust-same-line-macros/src/two_macros.rs");
    let source = std::fs::read_to_string(&fixture).unwrap();
    let file = "src/two_macros.rs";
    let report = no_mistakes_metrics::collect_rust_complexity_report(&source, file).unwrap();
    assert_eq!(report.opaque_macro_locations.len(), 2);
    let unanalyzable = report
        .opaque_macro_locations
        .into_iter()
        .map(
            |(line, column)| no_mistakes_rule_kernel::finding::RuleFinding {
                rule: "complexity".to_owned(),
                file: file.to_owned(),
                line,
                message: format!(
                    "cannot verify complexity: could not analyze Rust macro arguments on line {line}, column {column}; repair source syntax so this check can verify the file"
                ),
                import: None,
                target: Some("unanalyzable".to_owned()),
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
            },
        )
        .collect();
    let options = CompiledCrapOptions::compile(CrapRuleOptions::default()).unwrap();
    let baseline = BaselineIndex::build(RULE_ID, None, &[]).unwrap();
    let coverage = LineCoverage::new("/repository");
    let files = [FileComplexityInput {
        file: file.to_owned(),
        functions: report.functions,
        unanalyzable,
    }];
    let output = evaluate(EvaluateRequest {
        files: &files,
        coverage: &coverage,
        options: &options,
        baseline: &baseline,
        unanalyzable: Unanalyzable::Report,
        message: Some("Review opaque Rust macros."),
        includes: &|_| true,
    });
    assert_eq!(output.findings.len(), 2, "{:#?}", output.findings);
    assert!(output.findings.iter().all(|finding| finding.rule == RULE_ID
        && finding.line == 2
        && finding.target.as_deref() == Some("unanalyzable")
        && finding
            .message
            .starts_with("Review opaque Rust macros. cannot verify ")));
    assert_ne!(output.findings[0].message, output.findings[1].message);
}

#[test]
fn preserves_distinct_stale_baseline_findings_with_custom_message() {
    let file = "fixtures/metrics/crap/ceiling.rs";
    let functions = collect_rust_complexity(&fixture("ceiling.rs"), file).unwrap();
    let doc = parse_baseline_json(RULE_ID, &fixture("stale-baseline.json")).unwrap();
    let baseline = BaselineIndex::build(RULE_ID, Some(&doc), &[]).unwrap();
    let mut coverage = LineCoverage::new("/repository");
    coverage.add_lcov(fixture("ceiling.lcov").as_bytes());
    let options = CompiledCrapOptions::compile(CrapRuleOptions {
        max: Some(33),
        baseline_file: Some("stale-baseline.json".to_owned()),
        ..Default::default()
    })
    .unwrap();
    let files = [FileComplexityInput {
        file: file.to_owned(),
        functions,
        unanalyzable: Vec::new(),
    }];
    let output = evaluate(EvaluateRequest {
        files: &files,
        coverage: &coverage,
        options: &options,
        baseline: &baseline,
        unanalyzable: Unanalyzable::Report,
        message: Some("Keep CRAP baselines current."),
        includes: &|_| true,
    });
    assert_eq!(output.findings.len(), 2, "{:#?}", output.findings);
    assert!(output.findings.iter().all(|finding| {
        finding.rule == RULE_ID
            && finding.file == "stale-baseline.json"
            && finding.line == 1
            && finding.target.as_deref() == Some("stale-baseline")
            && finding
                .message
                .starts_with("Keep CRAP baselines current. stale baseline entry for ")
    }));
    assert!(output
        .findings
        .iter()
        .any(|finding| finding.message.contains("`classify`")));
    assert!(output
        .findings
        .iter()
        .any(|finding| finding.message.contains("`removed`")));
    assert_ne!(output.findings[0].message, output.findings[1].message);
}
