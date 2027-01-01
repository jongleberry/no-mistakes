use no_mistakes_metrics::FunctionComplexity;
use no_mistakes_rule_kernel::baseline::BaselineIndex;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rules_quality::complexity::{
    evaluate, parse_complexity_baseline, CompiledComplexityOptions, ComplexityRuleOptions,
    EvaluateRequest, FileComplexityInput, RULE_ID,
};
use no_mistakes_rules_quality::crap::CompiledCrapOptions;
use serde_json::json;

#[test]
fn omitted_file_limits_round_trip_but_null_is_invalid() {
    let raw = json!({"thresholds":[{"paths":["src/**"],"max":4}]});
    let options: ComplexityRuleOptions = serde_json::from_value(raw).unwrap();
    let encoded = serde_json::to_value(&options).unwrap();
    assert!(encoded.get("fileMax").is_none());
    assert!(encoded["thresholds"][0].get("fileMax").is_none());
    assert_eq!(
        serde_json::from_value::<ComplexityRuleOptions>(encoded).unwrap(),
        options
    );
    for config in [
        json!({"fileMax":null}),
        json!({"fileMax":3,"thresholds":[{"paths":["src/**"],"max":4,"fileMax":null}]}),
    ] {
        assert!(serde_json::from_value::<ComplexityRuleOptions>(config).is_err());
    }
}

#[test]
fn limits_are_positive_and_independent() {
    for value in [
        json!({"fileMax":0}),
        json!({"thresholds":[{"paths":["**"]}]}),
        json!({"thresholds":[{"paths":["**"],"fileMax":0}]}),
    ] {
        assert!(
            CompiledComplexityOptions::compile(serde_json::from_value(value).unwrap()).is_err()
        );
    }
    let options = json!({"thresholds":[
        {"paths":["src/**"], "fileMax":3},
        {"paths":["src/**"], "max":2,"fileMax":4}
    ]});
    let limits =
        CompiledComplexityOptions::compile(serde_json::from_value(options.clone()).unwrap())
            .unwrap();
    assert_eq!(limits.threshold_for("src/a.ts"), 2);
    assert_eq!(limits.file_threshold_for("src/a.ts"), Some(3));
    assert_eq!(limits.file_threshold_for("test/a.ts"), None);
    assert!(CompiledCrapOptions::compile(serde_json::from_value(options).unwrap()).is_err());
}

#[test]
fn file_ratchet_counts_every_callable_and_reports_only_three_contributors() {
    let doc = parse_complexity_baseline(include_str!(
        "../../../../test-cases/rules/complexity/fixture/file-total/baseline.json"
    ))
    .unwrap();
    let baseline = BaselineIndex::build(RULE_ID, Some(&doc.functions), &[]).unwrap();
    let options = CompiledComplexityOptions::compile(
        serde_json::from_value(json!({
            "fileMax":3
        }))
        .unwrap(),
    )
    .unwrap();
    let file = "src/grown.ts";
    for n in 2..=5 {
        let input = FileComplexityInput {
            file: file.into(),
            functions: (1..=n)
                .map(|line| FunctionComplexity {
                    alternate_lines: [None; 2],
                    file: file.into(),
                    name: format!("f{line}"),
                    start_line: line,
                    end_line: line,
                    complexity: 1,
                })
                .collect(),
            unanalyzable: vec![],
        };
        let result = evaluate(EvaluateRequest {
            files: &[input],
            options: &options,
            baseline: &baseline,
            file_totals: Some(&doc.totals),
            baseline_file: Some("baseline.json"),
            unanalyzable_policy: Unanalyzable::Report,
            custom_message: Some("Reduce branches"),
            in_scope: &|_| true,
        });
        match n {
            4 => assert!(result.findings.is_empty()),
            5 => {
                let finding = &result.findings[0];
                assert_eq!(finding.line, 0);
                assert!(finding.message.starts_with(
                    "Reduce branches: file cyclomatic complexity 5 exceeds baseline limit 4"
                ));
                assert!(finding.message.contains("`f1` (1), `f2` (1), `f3` (1)"));
                assert!(!finding.message.contains("f4"));
            }
            _ => {
                assert_eq!(result.findings[0].file, "baseline.json");
                assert_eq!(result.findings[0].target.as_deref(), Some("stale-baseline"));
            }
        }
    }
}

#[test]
fn total_limit_is_inclusive_and_does_not_replace_function_limits() {
    let baseline = BaselineIndex::build(RULE_ID, None, &[]).unwrap();
    let options = CompiledComplexityOptions::compile(
        serde_json::from_value(json!({"max": 1, "fileMax": 2})).unwrap(),
    )
    .unwrap();
    let files = [2, 3].map(|complexity| {
        let file = format!("src/score{complexity}.rs");
        FileComplexityInput {
            functions: vec![FunctionComplexity {
                alternate_lines: [None; 2],
                file: file.clone(),
                name: "parse".into(),
                start_line: 1,
                end_line: 4,
                complexity,
            }],
            file,
            unanalyzable: vec![],
        }
    });
    let result = evaluate(EvaluateRequest {
        files: &files,
        options: &options,
        baseline: &baseline,
        file_totals: None,
        baseline_file: None,
        unanalyzable_policy: Unanalyzable::Report,
        custom_message: None,
        in_scope: &|_| true,
    });
    assert_eq!(result.findings.len(), 3);
    let total = result.findings.iter().find(|f| f.line == 0).unwrap();
    assert_eq!(total.file, "src/score3.rs");
    assert!(total.message.contains("3 exceeds fileMax 2"));
}
