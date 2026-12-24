use no_mistakes_metrics::FunctionComplexity;
use no_mistakes_rule_kernel::baseline::{
    parse_baseline_json, BaselineEntry, BaselineFile, BaselineIndex, BASELINE_VERSION,
};
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::complexity::{
    evaluate, CompiledComplexityOptions, ComplexityRuleOptions, EvaluateRequest,
    FileComplexityInput, FolderThreshold, DEFAULT_MAX_COMPLEXITY, RULE_ID,
};

fn func(file: &str, name: &str, start_line: u32, complexity: u32) -> FunctionComplexity {
    FunctionComplexity {
        file: file.to_string(),
        name: name.to_string(),
        start_line,
        end_line: start_line + 5,
        complexity,
    }
}

#[test]
fn compile_options_validates_thresholds_and_exceptions() {
    let default_opts =
        CompiledComplexityOptions::compile(ComplexityRuleOptions::default()).unwrap();
    assert_eq!(default_opts.max, DEFAULT_MAX_COMPLEXITY);
    assert_eq!(
        default_opts.threshold_for("src/a.ts"),
        DEFAULT_MAX_COMPLEXITY
    );

    assert!(CompiledComplexityOptions::compile(ComplexityRuleOptions {
        max: Some(0),
        ..Default::default()
    })
    .is_err());

    assert!(CompiledComplexityOptions::compile(ComplexityRuleOptions {
        thresholds: vec![FolderThreshold {
            paths: vec![],
            max: Some(10),
            file_max: None,
        }],
        ..Default::default()
    })
    .is_err());

    assert!(CompiledComplexityOptions::compile(ComplexityRuleOptions {
        thresholds: vec![FolderThreshold {
            paths: vec!["src/**".to_string()],
            max: Some(0),
            file_max: None,
        }],
        ..Default::default()
    })
    .is_err());

    assert!(CompiledComplexityOptions::compile(ComplexityRuleOptions {
        thresholds: vec![FolderThreshold {
            paths: vec!["   ".to_string()],
            max: Some(10),
            file_max: None,
        }],
        ..Default::default()
    })
    .is_err());

    assert!(CompiledComplexityOptions::compile(ComplexityRuleOptions {
        thresholds: vec![FolderThreshold {
            paths: vec!["[invalid".to_string()],
            max: Some(10),
            file_max: None,
        }],
        ..Default::default()
    })
    .is_err());

    assert!(CompiledComplexityOptions::compile(ComplexityRuleOptions {
        baseline_file: Some("../escape.json".to_string()),
        ..Default::default()
    })
    .is_err());

    let dup = BaselineEntry {
        file: "src/a.ts".to_string(),
        symbol: "f".to_string(),
        max: 20,
        reason: None,
    };
    assert!(CompiledComplexityOptions::compile(ComplexityRuleOptions {
        exceptions: vec![dup.clone(), dup],
        ..Default::default()
    })
    .is_err());

    assert!(CompiledComplexityOptions::compile(ComplexityRuleOptions {
        exceptions: vec![BaselineEntry {
            file: "src/a.ts".to_string(),
            symbol: "f".to_string(),
            max: 0,
            reason: None,
        }],
        ..Default::default()
    })
    .is_err());
}

#[test]
fn folder_thresholds_apply_first_match_and_fallback_to_default() {
    let options = CompiledComplexityOptions::compile(ComplexityRuleOptions {
        max: Some(12),
        thresholds: vec![
            FolderThreshold {
                paths: vec!["src/parsers/**".to_string()],
                max: Some(25),
                file_max: None,
            },
            FolderThreshold {
                paths: vec!["src/**".to_string()],
                max: Some(8),
                file_max: None,
            },
        ],
        ..Default::default()
    })
    .unwrap();

    assert_eq!(options.threshold_for("src/parsers/lex.rs"), 25);
    assert_eq!(options.threshold_for("src/api/handler.ts"), 8);
    assert_eq!(options.threshold_for("scripts/tool.ts"), 12);
}

#[test]
fn evaluate_enforces_thresholds_baselines_and_stale_ratchets() {
    let options = CompiledComplexityOptions::compile(ComplexityRuleOptions {
        max: Some(10),
        ..Default::default()
    })
    .unwrap();
    let baseline_file = BaselineFile {
        version: BASELINE_VERSION,
        entries: vec![
            BaselineEntry {
                file: "src/legacy.ts".to_string(),
                symbol: "grandfatheredOk".to_string(),
                max: 16,
                reason: None,
            },
            BaselineEntry {
                file: "src/legacy.ts".to_string(),
                symbol: "grandfatheredRegressed".to_string(),
                max: 14,
                reason: None,
            },
            BaselineEntry {
                file: "src/legacy.ts".to_string(),
                symbol: "nowSimple".to_string(),
                max: 15,
                reason: None,
            },
            BaselineEntry {
                file: "src/legacy.ts".to_string(),
                symbol: "deletedFn".to_string(),
                max: 18,
                reason: None,
            },
        ],
    };
    let baseline = BaselineIndex::build(RULE_ID, Some(&baseline_file), &[]).unwrap();
    let inputs = vec![FileComplexityInput {
        file: "src/legacy.ts".to_string(),
        functions: vec![
            func("src/legacy.ts", "grandfatheredOk", 1, 16),
            func("src/legacy.ts", "grandfatheredRegressed", 10, 15),
            func("src/legacy.ts", "nowSimple", 20, 4),
            func("src/legacy.ts", "newComplex", 30, 12),
        ],
        unanalyzable: Vec::new(),
    }];

    let diag = evaluate(EvaluateRequest {
        file_totals: None,
        files: &inputs,
        options: &options,
        baseline: &baseline,
        baseline_file: Some("baseline.json"),
        unanalyzable_policy: Unanalyzable::Report,
        custom_message: None,
        in_scope: &|_| true,
    });
    assert!(diag.advisories.is_empty());
    assert_eq!(diag.findings.len(), 4);
    assert!(diag.findings.iter().any(|f| f.file == "src/legacy.ts"
        && f.line == 10
        && f.target.as_deref() == Some("grandfatheredRegressed")));
    assert!(diag.findings.iter().any(|f| f.file == "src/legacy.ts"
        && f.line == 30
        && f.target.as_deref() == Some("newComplex")));
    assert_eq!(
        diag.findings
            .iter()
            .filter(|f| f.file == "baseline.json" && f.target.as_deref() == Some("stale-baseline"))
            .count(),
        2
    );
}

#[test]
fn evaluate_routes_unanalyzable_by_policy_and_skips_stale_checks_for_broken_file() {
    let options = CompiledComplexityOptions::compile(ComplexityRuleOptions::default()).unwrap();
    let baseline = BaselineIndex::build(
        RULE_ID,
        None,
        &[BaselineEntry {
            file: "src/broken.rs".to_string(),
            symbol: "keptWhileBroken".to_string(),
            max: 20,
            reason: None,
        }],
    )
    .unwrap();
    let broken = RuleFinding {
        rule: RULE_ID.to_string(),
        file: "src/broken.rs".to_string(),
        line: 1,
        message: "cannot verify complexity: parse error".to_string(),
        import: None,
        target: Some("unanalyzable".to_string()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    };
    let inputs = vec![FileComplexityInput {
        file: "src/broken.rs".to_string(),
        functions: Vec::new(),
        unanalyzable: vec![broken],
    }];

    let report = evaluate(EvaluateRequest {
        file_totals: None,
        files: &inputs,
        options: &options,
        baseline: &baseline,
        baseline_file: None,
        unanalyzable_policy: Unanalyzable::Report,
        custom_message: None,
        in_scope: &|_| true,
    });
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].target.as_deref(), Some("unanalyzable"));

    let advise = evaluate(EvaluateRequest {
        file_totals: None,
        files: &inputs,
        options: &options,
        baseline: &baseline,
        baseline_file: None,
        unanalyzable_policy: Unanalyzable::Advise,
        custom_message: Some("custom error"),
        in_scope: &|_| true,
    });
    assert!(advise.findings.is_empty());
    assert_eq!(advise.advisories.len(), 1);
    assert_eq!(
        advise.advisories[0].message,
        "custom error: cannot verify complexity: parse error"
    );

    let ignore = evaluate(EvaluateRequest {
        file_totals: None,
        files: &inputs,
        options: &options,
        baseline: &baseline,
        baseline_file: None,
        unanalyzable_policy: Unanalyzable::Ignore,
        custom_message: None,
        in_scope: &|_| true,
    });
    assert!(ignore.findings.is_empty());
    assert!(ignore.advisories.is_empty());
}

#[test]
fn evaluate_skips_stale_checks_for_unanalyzed_files_and_distinguishes_scoped_symbols() {
    let options = CompiledComplexityOptions::compile(ComplexityRuleOptions {
        max: Some(10),
        ..Default::default()
    })
    .unwrap();
    let baseline = BaselineIndex::build(
        RULE_ID,
        None,
        &[
            BaselineEntry {
                file: "src/not_in_partial_run.ts".to_string(),
                symbol: "existingElsewhere".to_string(),
                max: 25,
                reason: None,
            },
            BaselineEntry {
                file: "src/scoped.ts".to_string(),
                symbol: "left::helper".to_string(),
                max: 25,
                reason: None,
            },
        ],
    )
    .unwrap();
    let inputs = vec![FileComplexityInput {
        file: "src/scoped.ts".to_string(),
        functions: vec![
            func("src/scoped.ts", "left::helper", 2, 20),
            func("src/scoped.ts", "right::helper", 10, 20),
        ],
        unanalyzable: Vec::new(),
    }];
    let diag = evaluate(EvaluateRequest {
        file_totals: None,
        files: &inputs,
        options: &options,
        baseline: &baseline,
        baseline_file: None,
        unanalyzable_policy: Unanalyzable::Report,
        custom_message: None,
        in_scope: &|_| true,
    });
    assert_eq!(diag.findings.len(), 1);
    assert_eq!(diag.findings[0].file, "src/scoped.ts");
    assert_eq!(diag.findings[0].target.as_deref(), Some("right::helper"));

    let inline_stale = BaselineIndex::build(
        RULE_ID,
        None,
        &[
            BaselineEntry {
                file: "src/inline.ts".to_string(),
                symbol: "cleanNow".to_string(),
                max: 20,
                reason: None,
            },
            BaselineEntry {
                file: "src/inline.ts".to_string(),
                symbol: "goneNow".to_string(),
                max: 20,
                reason: None,
            },
            BaselineEntry {
                file: "src/inline.ts".to_string(),
                symbol: "regressed".to_string(),
                max: 12,
                reason: None,
            },
        ],
    )
    .unwrap();
    let inline_inputs = vec![FileComplexityInput {
        file: "src/inline.ts".to_string(),
        functions: vec![
            func("src/inline.ts", "cleanNow", 4, 2),
            func("src/inline.ts", "cleanNow", 8, 3),
            func("src/inline.ts", "regressed", 12, 15),
        ],
        unanalyzable: Vec::new(),
    }];
    let custom = evaluate(EvaluateRequest {
        file_totals: None,
        files: &inline_inputs,
        options: &options,
        baseline: &inline_stale,
        baseline_file: None,
        unanalyzable_policy: Unanalyzable::Report,
        custom_message: Some("custom complexity message"),
        in_scope: &|_| true,
    });
    assert_eq!(custom.findings.len(), 3);
    assert!(custom.findings.iter().any(|f| {
        f.target.as_deref() == Some("regressed")
            && f.message.starts_with("custom complexity message: ")
    }));
    assert!(custom.findings.iter().any(|f| {
        f.file == "src/inline.ts"
            && f.line == 4
            && f.target.as_deref() == Some("stale-baseline")
            && f.message
                .starts_with("custom complexity message: stale baseline entry for `cleanNow`")
    }));
    assert!(custom.findings.iter().any(|f| {
        f.file == "src/inline.ts"
            && f.line == 1
            && f.target.as_deref() == Some("stale-baseline")
            && f.message
                .starts_with("custom complexity message: stale baseline entry for `goneNow`")
    }));
}

#[test]
fn evaluate_preserves_same_line_opaque_macro_findings_with_custom_message() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/complexity/fixture/rust-same-line-macros/src/two_macros.rs");
    let source = std::fs::read_to_string(&fixture).unwrap();
    let file = "src/two_macros.rs";
    let report = no_mistakes_metrics::collect_rust_complexity_report(&source, file).unwrap();
    assert_eq!(report.opaque_macro_locations.len(), 2);
    assert_eq!(
        report.opaque_macro_locations[0].0,
        report.opaque_macro_locations[1].0
    );
    let unanalyzable = report
        .opaque_macro_locations
        .into_iter()
        .map(|(line, column)| RuleFinding {
            rule: RULE_ID.to_string(),
            file: file.to_string(),
            line,
            message: format!(
                "cannot verify complexity: could not analyze Rust macro arguments on line {line}, column {column}; repair source syntax so this check can verify the file"
            ),
            import: None,
            target: Some("unanalyzable".to_string()),
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        })
        .collect();
    let options = CompiledComplexityOptions::compile(ComplexityRuleOptions::default()).unwrap();
    let baseline = BaselineIndex::build(RULE_ID, None, &[]).unwrap();
    let inputs = [FileComplexityInput {
        file: file.to_string(),
        functions: report.functions,
        unanalyzable,
    }];
    let diag = evaluate(EvaluateRequest {
        file_totals: None,
        files: &inputs,
        options: &options,
        baseline: &baseline,
        baseline_file: None,
        unanalyzable_policy: Unanalyzable::Report,
        custom_message: Some("Review opaque Rust macros."),
        in_scope: &|_| true,
    });
    assert_eq!(diag.findings.len(), 2, "{:#?}", diag.findings);
    assert!(diag.findings.iter().all(|finding| finding.file == file
        && finding.line == 2
        && finding.target.as_deref() == Some("unanalyzable")
        && finding
            .message
            .starts_with("Review opaque Rust macros. cannot verify ")));
    assert_ne!(diag.findings[0].message, diag.findings[1].message);
}

#[test]
fn evaluate_preserves_distinct_stale_baseline_findings_with_custom_message() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/complexity/fixture/baseline/complexity-baseline.json");
    let doc = parse_baseline_json(RULE_ID, &std::fs::read_to_string(&fixture).unwrap()).unwrap();
    let baseline = BaselineIndex::build(RULE_ID, Some(&doc), &[]).unwrap();
    let options = CompiledComplexityOptions::compile(ComplexityRuleOptions {
        max: Some(3),
        ..Default::default()
    })
    .unwrap();
    let inputs = [FileComplexityInput {
        file: "src/legacy.ts".to_string(),
        functions: vec![
            func("src/legacy.ts", "grandfatheredOk", 1, 5),
            func("src/legacy.ts", "grandfatheredExceeded", 8, 4),
            func("src/legacy.ts", "nowClean", 19, 2),
        ],
        unanalyzable: Vec::new(),
    }];
    let diag = evaluate(EvaluateRequest {
        file_totals: None,
        files: &inputs,
        options: &options,
        baseline: &baseline,
        baseline_file: Some("complexity-baseline.json"),
        unanalyzable_policy: Unanalyzable::Report,
        custom_message: Some("Keep complexity baselines current."),
        in_scope: &|_| true,
    });
    assert_eq!(diag.findings.len(), 2, "{:#?}", diag.findings);
    assert!(diag.findings.iter().all(|finding| {
        finding.file == "complexity-baseline.json"
            && finding.line == 1
            && finding.target.as_deref() == Some("stale-baseline")
            && finding
                .message
                .starts_with("Keep complexity baselines current. stale baseline entry for ")
    }));
    assert!(diag
        .findings
        .iter()
        .any(|finding| finding.message.contains("`nowClean`")));
    assert!(diag
        .findings
        .iter()
        .any(|finding| finding.message.contains("`removedSymbol`")));
    assert_ne!(diag.findings[0].message, diag.findings[1].message);
}
