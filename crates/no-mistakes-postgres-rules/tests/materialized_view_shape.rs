use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_rules::materialized_view_shape::{
    compile, evaluate, Compiled, Options, RULE_ID,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::PathBuf;

#[derive(Deserialize)]
struct RuleDoc {
    rules: Vec<RuleEntry>,
}

#[derive(Deserialize)]
struct RuleEntry {
    message: Option<String>,
    #[serde(default)]
    options: Option<serde_yaml::Value>,
}

fn fixture_dir(scenario: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-materialized-view-shape/fixture")
        .join(scenario)
}

fn config_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-materialized-view-shape/configs")
        .join(format!("{name}.yml"))
}

fn compile_config(name: &str) -> anyhow::Result<(Compiled, Option<String>)> {
    let raw = std::fs::read_to_string(config_path(name))?;
    let doc: RuleDoc = serde_yaml::from_str(&raw)?;
    let rule = &doc.rules[0];
    let options: Options = match &rule.options {
        Some(value) => serde_yaml::from_value(value.clone())?,
        None => Options::default(),
    };
    Ok((compile(&options)?, rule.message.clone()))
}

fn run_case(scenario: &str, config: &str) -> Vec<RuleFinding> {
    let (compiled, message) = compile_config(config).unwrap();
    let json = std::fs::read_to_string(fixture_dir(scenario).join(&compiled.path)).unwrap();
    let catalog = SchemaCatalog::from_json(&json).unwrap();
    evaluate(&compiled, &catalog, message.as_deref())
}

fn targets(findings: &[RuleFinding]) -> BTreeSet<String> {
    findings
        .iter()
        .filter_map(|finding| finding.target.clone())
        .collect()
}

#[test]
fn fail_and_pass_catalogs_cover_index_and_base_table_controls() {
    let findings = run_case("fail", "advisory");
    let expected: BTreeSet<String> = [
        "bad_nested_view",
        "bad_no_indexes",
        "bad_no_unique",
        "bad_only_unique",
        "bad_partial_unique",
        "bad_expression_unique",
        "bad_invalid_unique",
        "bad_not_ready",
        "bad_not_live",
        "bad_unbounded",
        "bad_equality",
        "bad_unindexed",
        "bad_or",
        "bad_left_join",
        "bad_cte",
        "bad_scalar_subquery",
        "bad_limit",
        "bad_unknown",
        "bad_parse",
    ]
    .into_iter()
    .map(|name| format!("materialized-view:{name}"))
    .collect();
    assert_eq!(targets(&findings), expected);
    assert!(findings
        .iter()
        .all(|finding| finding.rule == RULE_ID && finding.file == "schema.json"));
    assert!(run_case("pass", "pass").is_empty());
}

#[test]
fn option_toggles_change_only_selected_requirements() {
    let zero = targets(&run_case("fail", "zero-additional"));
    assert!(!zero.contains("materialized-view:bad_only_unique"));
    assert!(zero.contains("materialized-view:bad_no_unique"));
    assert!(zero.contains("materialized-view:bad_unbounded"));

    let two = targets(&run_case("fail", "two-additional"));
    assert!(two.contains("materialized-view:good_range"));
    assert!(!two.contains("materialized-view:good_extra_two"));
    assert!(two.contains("materialized-view:bad_unbounded"));

    let no_window = targets(&run_case("fail", "no-window-functions"));
    assert!(no_window.contains("materialized-view:good_window"));
    assert!(!no_window.contains("materialized-view:good_time"));

    let no_allow = targets(&run_case("fail", "no-base-allow"));
    assert!(no_allow.contains("materialized-view:good_allowed"));

    let allowed = targets(&run_case("fail", "allow"));
    assert!(!allowed.contains("materialized-view:bad_unbounded"));
    assert!(allowed.contains("materialized-view:bad_left_join"));
}

#[test]
fn edges_legacy_indexes_and_view_paths_keep_expected_findings() {
    let edge_findings = run_case("edges", "edges");
    assert!(edge_findings.iter().any(|finding| finding.target.as_deref()
        == Some("materialized-view:bad_recursive")
        && finding.message.contains("recursive view")));
    assert_eq!(targets(&edge_findings).len(), 33);

    let legacy = run_case("legacy-index-data", "advisory");
    assert_eq!(legacy.len(), 1);
    assert!(legacy[0].target.is_none());
    assert!(legacy[0]
        .message
        .contains("catalog lacks materialized-view index data"));

    assert_eq!(run_case("empty-index-data", "advisory").len(), 4);

    let view_paths = run_case("view-read-path", "advisory");
    assert_eq!(view_paths.len(), 4);
    assert!(view_paths.iter().any(|finding| finding
        .message
        .contains("records via view wrapper_view -> view some_view;")));

    let collision = targets(&run_case("collision", "collision"));
    assert_eq!(
        collision,
        BTreeSet::from([
            "materialized-view:bad_collision".to_string(),
            "materialized-view:bad_qualified_view".to_string(),
        ])
    );
    let lookup_windows = targets(&run_case("lookup-windows", "advisory"));
    assert!(lookup_windows.contains("materialized-view:bad_aggregate_driver"));
    assert!(lookup_windows.contains("materialized-view:bad_alias_shadow"));
    assert!(lookup_windows.contains("materialized-view:bad_multiple_values"));
    assert!(!lookup_windows.contains("materialized-view:good_multiple_values"));
    assert!(!lookup_windows.contains("materialized-view:good_select_from_values"));
    assert!(lookup_windows.contains("materialized-view:bad_left_join_multiple_values"));
    assert!(!lookup_windows.contains("materialized-view:good_partial_range_matched"));
    assert!(lookup_windows.contains("materialized-view:bad_partial_range_or"));
    assert!(!lookup_windows.contains("materialized-view:good_correlated_exists_pk"));
    assert!(!lookup_windows.contains("materialized-view:good_correlated_not_exists_pk"));
    assert!(!lookup_windows.contains("materialized-view:good_correlated_scalar_pk"));
    assert!(!lookup_windows.contains("materialized-view:good_correlated_exists_mat_cte"));
    assert!(!lookup_windows.contains("materialized-view:good_in_subquery_pk"));
    assert!(lookup_windows.contains("materialized-view:bad_not_in_subquery_pk"));
    assert!(lookup_windows.contains("materialized-view:bad_correlated_exists_shadowed"));
    assert!(lookup_windows.contains("materialized-view:bad_correlated_exists_nonunique"));
    assert!(lookup_windows.contains("materialized-view:bad_correlated_exists_unbounded_outer"));
    assert!(!lookup_windows.contains("materialized-view:good_grouped_cte_driver"));
    assert!(lookup_windows.contains("materialized-view:bad_grouped_cte_unbounded"));
    assert!(!lookup_windows.contains("materialized-view:good_union_cte_exists_pk"));
    assert!(!lookup_windows.contains("materialized-view:good_view_pushdown_pk"));
    assert!(lookup_windows.contains("materialized-view:bad_view_pushdown_distinct"));
    assert!(lookup_windows.contains("materialized-view:bad_view_pushdown_mixed"));
    assert!(!lookup_windows.contains("materialized-view:good_in_subquery_unique_constraint"));
    assert!(!lookup_windows.contains("materialized-view:good_in_subquery_unique_index"));
    assert!(lookup_windows.contains("materialized-view:bad_in_subquery_nonunique"));
    assert!(lookup_windows.contains("materialized-view:bad_in_subquery_unbounded_lhs"));
    assert!(lookup_windows.contains("materialized-view:bad_in_subquery_bare_lhs"));
    assert!(!lookup_windows.contains("materialized-view:good_mixed_values_window"));
    assert!(lookup_windows.contains("materialized-view:bad_mixed_values_equality"));
    assert!(!lookup_windows.contains("materialized-view:good_select_from_values_bare"));
    assert!(!lookup_windows.contains("materialized-view:good_view_pushdown_or_pk"));
    assert!(!lookup_windows.contains("materialized-view:good_correlated_exists_combined_pin"));
    assert!(lookup_windows.contains("materialized-view:bad_in_subquery_or"));
    assert!(lookup_windows.contains("materialized-view:bad_in_subquery_projection"));
    assert!(lookup_windows.contains("materialized-view:bad_in_subquery_negated"));
    assert!(lookup_windows.contains("materialized-view:bad_view_pushdown_window"));
    assert!(lookup_windows.contains("materialized-view:bad_view_pushdown_srf"));
    assert!(lookup_windows.contains("materialized-view:bad_view_pushdown_volatile"));
    assert!(lookup_windows.contains("materialized-view:bad_view_pushdown_cte_reuse_bare"));
    assert!(lookup_windows.contains("materialized-view:bad_in_subquery_limit"));
    assert!(lookup_windows.contains("materialized-view:bad_in_subquery_fetch"));
    assert!(!lookup_windows.contains("materialized-view:good_in_subquery_ordered_pk"));
    assert!(lookup_windows.contains("materialized-view:bad_in_subquery_outer_qualifier"));
    assert!(lookup_windows.contains("materialized-view:bad_view_pushdown_subquery_same_table"));
    assert!(!lookup_windows.contains("materialized-view:good_view_pushdown_subquery_bounded"));
    assert!(lookup_windows.contains("materialized-view:bad_values_partial_index_eq"));
    assert!(lookup_windows.contains("materialized-view:bad_values_partial_index_range"));
    assert!(!lookup_windows.contains("materialized-view:good_values_partial_index_explicit"));
    assert!(!lookup_windows.contains("materialized-view:good_values_pk_join"));
    assert!(!lookup_windows.contains("materialized-view:good_select_from_values_pk_join"));
    assert!(lookup_windows.contains("materialized-view:bad_values_nonunique_join"));
    assert!(!lookup_windows.contains("materialized-view:good_mixed_values_pk_join"));
    assert!(lookup_windows.contains("materialized-view:bad_in_subquery_distinct_on"));
    assert!(lookup_windows.contains("materialized-view:bad_in_subquery_having"));
    assert!(!lookup_windows.contains("materialized-view:good_in_subquery_distinct_pk"));
    assert!(lookup_windows.contains("materialized-view:bad_partial_range_reversed"));
    assert!(lookup_windows.contains("materialized-view:bad_partial_range_cast"));
    assert!(lookup_windows.contains("materialized-view:bad_partial_range_reversed_cast"));
    assert!(!lookup_windows.contains("materialized-view:good_partial_range_reversed_predicate"));
}

#[test]
fn large_catalog_benchmark_fixture_is_compliant() {
    let (compiled, message) = compile_config("large-catalog").unwrap();
    let json = std::fs::read_to_string(fixture_dir("large-catalog").join(&compiled.path)).unwrap();
    let catalog = SchemaCatalog::from_json(&json).unwrap();
    assert_eq!(
        catalog.views().filter(|view| view.materialized).count(),
        480
    );
    assert!(evaluate(&compiled, &catalog, message.as_deref()).is_empty());
}

#[test]
fn invalid_configs_fail_during_option_parsing_or_compilation() {
    for (name, expected) in [
        ("invalid-reason", "reason"),
        ("invalid-min", "expected u64"),
        ("invalid-window-name", "windowFunctions"),
        ("invalid-window-target", "windowFunctions"),
        ("duplicate-base-allow", "allowBaseTables"),
        ("empty-base-table", "allowBaseTables"),
    ] {
        let error = compile_config(name).err().unwrap().to_string();
        assert!(error.contains(expected), "{name}: {error}");
    }
}

#[test]
fn configuration_can_omit_the_saved_catalog() {
    let (compiled, _) = compile_config("missing-catalog").unwrap();
    assert!(compiled.path.is_empty());
}
