use crate::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactPlan,
};
use crate::codebase::rules::complexity::{
    analyze_complexity, check_with_files, collect_report, diagnostics_prepared, required_files,
    ComplexityApiOptions, ComplexityDemand, RULE_ID,
};
use crate::codebase::rules::source_store_for_files;
use crate::config::v2::NoMistakesConfig;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn metrics_fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/metrics/complexity")
        .canonicalize()
        .expect("canonicalize metrics fixture dir")
}

#[test]
fn complexity_shares_single_oxc_parse_with_other_ts_rules() {
    let root = metrics_fixture_dir();
    let ts_file = root.join("ts_decision_points.ts");
    let files = vec![ts_file.clone()];
    let sources = source_store_for_files(&files);

    let mut plan = CheckFactPlan {
        imports: true,
        symbols: true,
        ..Default::default()
    };
    let mut demand = BTreeMap::new();
    demand.insert(
        ts_file.clone(),
        ComplexityDemand::for_optional_chaining(false),
    );
    plan.complexity_paths = Arc::new(demand);

    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        files.clone(),
        Vec::new(),
        plan,
        None,
        Arc::clone(&sources),
    );

    assert_eq!(
        facts.stats.files_parsed, 1,
        "TS file must be parsed exactly once even when imports, symbols, and complexity are all demanded"
    );
    let report = collect_report(&root, &files, false, false, Some(&facts), &sources).unwrap();
    assert_eq!(report.files_analyzed, 1);
    assert!(report.unanalyzable.is_empty());
    assert!(report
        .functions
        .iter()
        .any(|f| f.name == "allLoops" && f.complexity == 6));
}

#[test]
fn complexity_evaluates_both_ts_and_rust_from_saved_fixtures() {
    let root = metrics_fixture_dir();
    let files = vec![
        root.join("ts_decision_points.ts"),
        root.join("rust_decision_points.rs"),
    ];
    let config: NoMistakesConfig = serde_yaml::from_str(
        r#"
rules:
  - rule: complexity
    scope: repository
    options:
      max: 4
"#,
    )
    .unwrap();
    let findings = check_with_files(&root, &config, &files).unwrap();
    let names: Vec<(&str, Option<&str>)> = findings
        .iter()
        .map(|f| (f.file.as_str(), f.target.as_deref()))
        .collect();
    assert_eq!(
        names,
        vec![
            ("rust_decision_points.rs", Some("loops")),
            ("rust_decision_points.rs", Some("match_arms_and_guards")),
            ("ts_decision_points.ts", Some("ternaryAndLogical")),
            ("ts_decision_points.ts", Some("allLoops")),
        ]
    );
}

#[test]
fn required_files_merges_optional_chaining_demands_for_same_ts_file() {
    let root = metrics_fixture_dir();
    let ts_file = root.join("ts_optional_chaining.ts");
    let config: NoMistakesConfig = serde_yaml::from_str(
        r#"
rules:
  - rule: complexity
    scope: repository
    options:
      max: 10
      countOptionalChaining: false
  - rule: complexity
    scope: repository
    options:
      max: 10
      countOptionalChaining: true
"#,
    )
    .unwrap();
    let required = required_files(&root, &config, std::slice::from_ref(&ts_file), None).unwrap();
    assert_eq!(
        required.get(&ts_file),
        Some(&ComplexityDemand {
            duplication: false,
            standard: true,
            optional_chaining: true,
            declarations: false,
            structural_lines: false,
            reexport_lines: false,
        })
    );
}

#[test]
fn diagnostics_prepared_reports_rust_parse_failure_as_unanalyzable() {
    let root = metrics_fixture_dir();
    let files = vec![root.join("rust_malformed.rs")];
    let sources = source_store_for_files(&files);
    let config: NoMistakesConfig = serde_yaml::from_str(
        r#"
rules:
  - rule: complexity
    scope: repository
    options:
      unanalyzable: advise
"#,
    )
    .unwrap();
    let diag = diagnostics_prepared(&root, &config, &files, None, &sources, None, false).unwrap();
    assert!(diag.findings.is_empty());
    assert_eq!(diag.advisories.len(), 1);
    assert_eq!(diag.advisories[0].rule, RULE_ID);
    assert_eq!(diag.advisories[0].target.as_deref(), Some("unanalyzable"));
}

#[test]
fn complexity_covers_error_branches_and_programmatic_api_filters() {
    let root = metrics_fixture_dir();
    let ts_file = root.join("ts_decision_points.ts");
    let sources = source_store_for_files(std::slice::from_ref(&ts_file));
    let config: NoMistakesConfig = serde_yaml::from_str(
        r#"
rules:
  - rule: complexity
    scope: repository
    options:
      max: 4
"#,
    )
    .unwrap();
    assert!(diagnostics_prepared(
        &root,
        &config,
        std::slice::from_ref(&ts_file),
        None,
        &sources,
        None,
        false,
    )
    .is_err());

    let missing_projection = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        vec![ts_file.clone()],
        Vec::new(),
        CheckFactPlan::default(),
        None,
        Arc::clone(&sources),
    );
    assert!(diagnostics_prepared(
        &root,
        &config,
        std::slice::from_ref(&ts_file),
        Some(&missing_projection),
        &sources,
        None,
        false,
    )
    .is_err());

    let missing_rust = root.join("does_not_exist_complexity.rs");
    let rust_sources = source_store_for_files(std::slice::from_ref(&missing_rust));
    let rust_diag = diagnostics_prepared(
        &root,
        &config,
        std::slice::from_ref(&missing_rust),
        None,
        &rust_sources,
        None,
        false,
    )
    .unwrap();
    assert_eq!(rust_diag.findings.len(), 1);

    let missing_baseline_cfg: NoMistakesConfig = serde_yaml::from_str(
        r#"
rules:
  - rule: complexity
    scope: repository
    options:
      baselineFile: missing-baseline.json
"#,
    )
    .unwrap();
    assert!(diagnostics_prepared(
        &root,
        &missing_baseline_cfg,
        &[],
        None,
        &sources,
        None,
        false,
    )
    .is_err());

    let api_discovered = analyze_complexity(&ComplexityApiOptions {
        root: Some(root.clone()),
        files: Vec::new(),
        include: vec!["ts_decision_points.ts".to_string()],
        exclude: vec!["rust_*".to_string()],
        count_optional_chaining: false,
        include_generated: false,
    })
    .unwrap();
    assert_eq!(api_discovered.files_analyzed, 1);

    let api_abs = analyze_complexity(&ComplexityApiOptions {
        root: Some(root.clone()),
        files: vec![ts_file.clone(), root.join("types.d.ts")],
        include: Vec::new(),
        exclude: Vec::new(),
        count_optional_chaining: false,
        include_generated: false,
    })
    .unwrap();
    assert_eq!(api_abs.files_analyzed, 1);

    assert!(analyze_complexity(&ComplexityApiOptions {
        root: Some(root.join("nonexistent-dir")),
        ..Default::default()
    })
    .is_err());

    assert!(analyze_complexity(&ComplexityApiOptions {
        root: Some(root.clone()),
        include: vec!["[bad".to_string()],
        ..Default::default()
    })
    .is_err());

    assert!(analyze_complexity(&ComplexityApiOptions {
        root: Some(root.clone()),
        exclude: vec!["[bad".to_string()],
        ..Default::default()
    })
    .is_err());

    let bad_configs = [
        "rules:\n  - rule: complexity\n    scope: repository\n    options:\n      max: bad\n",
        "rules:\n  - rule: complexity\n    scope: repository\n    options:\n      unanalyzable: bad\n",
        "rules:\n  - rule: complexity\n    scope: repository\n    options:\n      max: 0\n",
        "rules:\n  - rule: complexity\n    scope: repository\n    include:\n      - \"[bad\"\n",
        "rules:\n  - rule: complexity\n    scope: repository\n    options:\n      baselineFile: baseline-valid.json\n      exceptions:\n        - file: src/legacy.ts\n          symbol: legacyDispatch\n          max: 12\n",
    ];
    for yaml in bad_configs {
        let cfg: NoMistakesConfig = serde_yaml::from_str(yaml).unwrap();
        assert!(diagnostics_prepared(&root, &cfg, &[], None, &sources, None, false).is_err());
    }
    let bad_max: NoMistakesConfig = serde_yaml::from_str(bad_configs[2]).unwrap();
    assert!(check_with_files(&root, &bad_max, &[]).is_err());

    assert!(collect_report(
        &root,
        std::slice::from_ref(&ts_file),
        false,
        false,
        None,
        &sources
    )
    .is_err());

    let mut plan_a = CheckFactPlan::default();
    let mut demand_a = BTreeMap::new();
    demand_a.insert(
        ts_file.clone(),
        ComplexityDemand::for_optional_chaining(false),
    );
    plan_a.complexity_paths = Arc::new(demand_a);
    let mut plan_b = CheckFactPlan::default();
    let mut demand_b = BTreeMap::new();
    demand_b.insert(
        ts_file.clone(),
        ComplexityDemand::for_optional_chaining(true),
    );
    plan_b.complexity_paths = Arc::new(demand_b);
    plan_a.include(plan_b);
    assert_eq!(
        plan_a.complexity_paths.get(&ts_file),
        Some(&ComplexityDemand {
            duplication: false,
            standard: true,
            optional_chaining: true,
            declarations: false,
            structural_lines: false,
            reexport_lines: false,
        })
    );
}

/// Suppression reads the comments that the shared fact pass collected. It must not
/// parse the file again when the audit, which normally hands them over, is off.
#[test]
fn a_same_line_comment_needs_no_second_parse_without_the_audit() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/disable-directive-comments/fixture/audit-off")
        .canonicalize()
        .unwrap();
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let result = {
        let _guard = no_mistakes::diagnostics::InvocationGuard::install(Arc::clone(&observer));
        crate::check_runner::run_all_with_evidence(root, None, None, false, false).unwrap()
    };
    let lines: Vec<_> = result
        .rules
        .iter()
        .map(|finding| (finding.file.as_str(), finding.line))
        .collect();
    assert_eq!(lines, [("src/pick.tsx", 5)]);
    let work = observer.snapshot().work;
    for metric in ["parse.files", "parse.files_after_extract"] {
        assert_eq!(work.get(metric), Some(&1), "{metric}: {work:#?}");
    }
}

#[test]
fn complexity_api_filters_generated_headers_before_parse() {
    let mut options = ComplexityApiOptions {
        root: Some(metrics_fixture_dir().join("csharp-generated")),
        include: vec!["generated*.cs".into()],
        ..Default::default()
    };
    let skipped = analyze_complexity(&options).unwrap();
    assert_eq!(skipped.files_analyzed, 0);
    assert!(skipped.unanalyzable.is_empty());
    options.include_generated = true;
    let included = analyze_complexity(&options).unwrap();
    assert!(included
        .functions
        .iter()
        .any(|f| f.file == "generated_ok.cs"));
    assert!(included
        .unanalyzable
        .iter()
        .any(|f| f.file == "generated_if_header.cs"));
}
