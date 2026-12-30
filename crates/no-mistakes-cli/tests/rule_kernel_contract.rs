use no_mistakes::codebase::rules::{
    source_store_for_files, suppress_domain_findings_with_sources, FindingCause, RuleFinding,
    SuppressedFinding, SuppressionTarget,
};
use no_mistakes::config::v2::schema::{CiConfig, QueuesTopLevelConfig, RuleDef};
use no_mistakes::config::v2::{DisableDirectivePolicy, Effort, Unanalyzable};
use no_mistakes::diagnostics::{InvocationObserver, TimingKind};
use no_mistakes_rule_kernel::baseline::{read_baseline_file, BASELINE_VERSION};
use no_mistakes_rule_kernel::suppression::SuppressionDirectiveKind;
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

fn assert_same_type<T>(_reexported: fn(T), _kernel: fn(T)) {}

#[test]
fn source_store_and_reexports_bridge_rule_kernel_sources_and_suppression() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");

    // Type-identity checks across the re-export boundary.
    let finding = RuleFinding {
        rule: "my-rule".to_string(),
        file: "safe.ts".to_string(),
        line: 1,
        message: "example".to_string(),
        import: None,
        target: None,
        causes: vec![FindingCause {
            kind: "contract",
            file: "safe.ts".to_string(),
            line: Some(1),
            callee: None,
            detail: "checked".to_string(),
        }],
        uncovered_lines: Vec::new(),
    };
    let kernel_finding: no_mistakes_rule_kernel::finding::RuleFinding = finding.clone();
    let kernel_policy: no_mistakes_rule_kernel::file_diagnostics::Unanalyzable =
        Unanalyzable::Advise;
    assert_eq!(kernel_finding.rule, "my-rule");
    assert_eq!(
        kernel_policy,
        no_mistakes_rule_kernel::file_diagnostics::Unanalyzable::Advise
    );
    assert_same_type::<Arc<InvocationObserver>>(
        |_: Arc<InvocationObserver>| {},
        |_: Arc<no_mistakes_rule_kernel::diagnostics::InvocationObserver>| {},
    );
    assert_same_type::<TimingKind>(
        |_: TimingKind| {},
        |_: no_mistakes_rule_kernel::diagnostics::TimingKind| {},
    );
    assert_same_type::<Effort>(
        |_: Effort| {},
        |_: no_mistakes_rule_kernel::config::analysis_policy::Effort| {},
    );
    assert_same_type::<RuleDef>(
        |_: RuleDef| {},
        |_: no_mistakes_rule_kernel::config::rules::RuleDef| {},
    );
    assert_same_type::<DisableDirectivePolicy>(
        |_: DisableDirectivePolicy| {},
        |_: no_mistakes_rule_kernel::config::rules::DisableDirectivePolicy| {},
    );
    assert_same_type::<CiConfig>(
        |_: CiConfig| {},
        |_: no_mistakes_rule_kernel::config::ci_checks::CiConfig| {},
    );
    assert_same_type::<QueuesTopLevelConfig>(
        |_: QueuesTopLevelConfig| {},
        |_: no_mistakes_rule_kernel::config::queues::QueuesTopLevelConfig| {},
    );

    // SourceStore implements RuleSources for baseline loading.
    let baseline_path = repo_root.join("fixtures/metrics/complexity/baseline-valid.json");
    let baseline_store = source_store_for_files(&[baseline_path]);
    let baseline = read_baseline_file(
        &repo_root,
        "complexity",
        "fixtures/metrics/complexity/baseline-valid.json",
        &baseline_store,
    )
    .unwrap();
    assert_eq!(baseline.version, BASELINE_VERSION);
    assert_eq!(baseline.entries.len(), 1);
    assert_eq!(baseline.entries[0].symbol, "legacyDispatch");

    // SourceStore implements SuppressionSources for domain suppression accounting.
    let suppression_root = repo_root.join("fixtures/rules/suppression/repo-relative");
    let suppression_store = source_store_for_files(&[suppression_root.join("safe.ts")]);
    let mut findings = vec![finding];
    let suppressed: Vec<SuppressedFinding> = suppress_domain_findings_with_sources(
        &suppression_root,
        &mut findings,
        &suppression_store,
        |item| SuppressionTarget {
            domain: "rules",
            rule: &item.rule,
            file: &item.file,
            line: Some(item.line),
            reason: &item.message,
            identity: None,
        },
    );
    assert!(findings.is_empty());
    assert_eq!(suppressed.len(), 1);
    assert_eq!(suppressed[0].rule, "my-rule");
    assert_eq!(suppressed[0].directive.kind, SuppressionDirectiveKind::File);
}

#[test]
fn check_reports_stale_baseline_entries_from_complete_coverage() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-baseline/empty-discovery");
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "rule_kernel_empty_discovery",
        &[("empty_discovery", root, PathBuf::new())],
        &[],
        &[],
    );
    let output = &reports["empty_discovery"];
    assert_eq!(output["exitCode"], 1);
    assert_eq!(
        output["report"]["baselineRatchet"],
        json!({
            "baselineFile": ".no-mistakes-baseline.json",
            "baselineUpdated": false,
            "counts": {
                "unanalyzable": {"new": 0, "baselined": 0, "exempted": 0, "stale": 1},
            },
            "new": [],
            "baselined": [],
            "exempted": [],
            "stale": [{
                "kind": "unanalyzable",
                "file": "src/deleted.ts",
                "fingerprint": "9a5833918cbaa487395202063f447fed",
                "count": 1,
            }],
        })
    );
}

#[test]
fn authored_options_round_trip_without_a_parser_type() {
    use no_mistakes::config::v2::schema::RuleOptions;

    let rule: RuleDef =
        serde_yaml::from_str(include_str!("../../../test-cases/rust-api/rule.yml")).unwrap();
    let options: &RuleOptions = &rule.options;
    let raw = options.decode::<serde_json::Value>().unwrap();
    assert_eq!(raw, json!({"effort":"low","limit":7,"labels":["on","007"]}));
    assert_eq!(RuleOptions::new(&raw).unwrap(), *options);
    assert_eq!(
        rule.try_rule_options::<serde_json::Value>().unwrap(),
        json!({"limit":7,"labels":["on","007"]})
    );
    assert_eq!(serde_json::to_value(&rule).unwrap()["options"], raw);

    let mut empty = RuleOptions::default();
    assert!(empty.is_empty());
    empty.set("label", "on").unwrap();
    assert!(empty.contains_key("label"));
    assert_eq!(empty.string("label"), Some("on"));
    assert!(RuleOptions::new(42).unwrap().set("limit", 1).is_err());
}

#[test]
fn authored_options_preserve_non_string_keys_and_tags_during_edits() {
    use no_mistakes::config::v2::schema::RuleOptions;

    let mut rule: RuleDef =
        serde_yaml::from_str(include_str!("../../../test-cases/rust-api/nested.yml")).unwrap();
    let overrides = rule.options["overrides"].clone();
    let groups = rule.options.get_mut("groups").unwrap();
    assert_eq!(groups[0]["count"].as_u64(), Some(7));
    groups[0]["name"] = "sample".into();
    *groups = groups
        .as_sequence()
        .unwrap()
        .filter(|group| group["enabled"].as_bool() == Some(true))
        .cloned()
        .collect();
    assert_eq!(groups[0]["name"], "sample");
    assert_eq!(groups.as_sequence().unwrap().len(), 1);
    assert_eq!(rule.options.keys().unwrap().count(), 2);
    let saved = serde_yaml::to_string(&rule.options).unwrap();
    assert!(saved.contains("42: !limit 12"), "{saved}");
    let mut restored: RuleOptions = serde_yaml::from_str(&saved).unwrap();
    assert_eq!(restored.remove("overrides"), Some(overrides));
    restored.retain_keys(|key| key.as_str() != Some("groups"));
    assert_eq!(restored, RuleOptions::empty_mapping());
}

#[test]
fn authored_options_inherit_project_settings_from_null() {
    let config = no_mistakes::config::v2::discover::parse_v2_config_quiet(
        Path::new("."),
        include_str!("../../../test-cases/rust-api/project.yml"),
        Path::new(".no-mistakes.yml"),
    )
    .unwrap();
    let options = &config.rules[0].options;
    assert_eq!(options["importSpecifier"], "@synthetic/ledger");
    assert_eq!(options["trustedSqlTags"][0]["name"], "statement");
    assert_eq!(options["sqlInclude"][0], "ledger/ddl/**");
    assert_eq!(options["sqlIncludeLocked"], true);
}
