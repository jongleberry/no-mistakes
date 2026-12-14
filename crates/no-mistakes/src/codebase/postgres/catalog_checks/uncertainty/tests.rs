use super::*;
use crate::config::v2::schema::{RuleDef, RuleScope, RuleSeverity, RuleTestTargets};
use no_mistakes_postgres_engine::SchemaCoverageCategory as Category;

fn rule(rule_id: &str) -> RuleDef {
    RuleDef {
        resolved_analysis: None,
        resolved_application_index: None,
        selector_skipped: false,
        delegate_sql_gaps: false,
        name: None,
        rule: rule_id.into(),
        message: None,
        enabled: true,
        projects: Vec::new(),
        tests: RuleTestTargets::default(),
        scope: Some(RuleScope::Repository),
        include: Vec::new(),
        exclude: Vec::new(),
        options: serde_yaml::Value::Null,
        severity: RuleSeverity::Error,
        report_unused_allow_entries: None,
    }
}

fn gap(category: Category) -> ReplayGap {
    ReplayGap {
        file: "01.sql".into(),
        line: 3,
        reason: "unknown DDL".into(),
        category,
        view_kind: None,
        routine_applies: None,
        ordering_partial: false,
        routine_only: false,
    }
}

fn ordering_gap(category: Category) -> ReplayGap {
    ReplayGap {
        ordering_partial: true,
        ..gap(category)
    }
}

#[test]
fn ordering_partial_gaps_survive_only_for_facet_dependent_rules() {
    for (rule_id, expected) in [
        ("postgres-column-naming", false),
        ("postgres-table-shape", false),
        ("postgres-required-comments", false),
    ] {
        assert_eq!(
            finding(&rule(rule_id), &ordering_gap(Category::Columns)).is_some(),
            expected,
            "{rule_id}"
        );
    }
    // Ordering rows never carry comments, so only a column-checking
    // required-comments application keeps ordering-covered column gaps.
    let mut columns_rule = rule("postgres-required-comments");
    columns_rule.options = serde_yaml::from_str("objects: [table, column]").unwrap();
    assert!(finding(&columns_rule, &ordering_gap(Category::Columns)).is_some());
    let tables = rule("postgres-required-comments");
    assert!(finding(&tables, &gap(Category::Columns)).is_none());
    assert!(finding(&tables, &gap(Category::ColumnComments)).is_none());
    assert!(finding(&tables, &gap(Category::TableComments)).is_some());
    assert!(finding(
        &rule("postgres-required-comments"),
        &ordering_gap(Category::Columns)
    )
    .is_none());
    assert!(finding(&columns_rule, &gap(Category::Columns)).is_some());
    let mut array = rule("postgres-array-columns");
    array.options = serde_yaml::from_str("allowEnumElements: true").unwrap();
    assert!(finding(&array, &ordering_gap(Category::Columns)).is_some());
    assert!(finding(
        &rule("postgres-array-columns"),
        &ordering_gap(Category::Columns)
    )
    .is_none());
}

#[test]
fn finding_maps_rule_coverage_requirements_to_replay_categories() {
    for (rule_id, category, expected) in [
        ("postgres-table-shape", Category::Columns, true),
        ("postgres-lock-ordering", Category::Indexes, true),
        ("postgres-column-naming", Category::Columns, true),
        ("postgres-column-naming", Category::Constraints, false),
        (
            "postgres-status-with-lifecycle-timestamps",
            Category::Partitions,
            true,
        ),
        ("postgres-explicit-columns", Category::Columns, true),
        ("postgres-required-predicates", Category::Partitions, true),
        ("postgres-sql-shape-policy", Category::Constraints, true),
        ("postgres-key-column-types", Category::Constraints, true),
        ("postgres-redundant-index", Category::Indexes, true),
        ("postgres-redundant-index", Category::Columns, false),
    ] {
        assert_eq!(
            finding(&rule(rule_id), &gap(category)).is_some(),
            expected,
            "{rule_id} {category:?}"
        );
    }
    let mut foreign_keys = rule("postgres-column-naming");
    foreign_keys.options = serde_yaml::from_str("foreignKeys: []").unwrap();
    assert!(finding(&foreign_keys, &gap(Category::Constraints)).is_some());
}

#[test]
fn shape_rules_ignore_gaps_in_categories_their_scan_never_consumes() {
    for (rule_id, category, expected) in [
        ("postgres-array-columns", Category::Indexes, false),
        ("postgres-array-columns", Category::Columns, true),
        ("postgres-array-columns", Category::Triggers, false),
        ("postgres-required-comments", Category::Constraints, false),
        ("postgres-object-naming", Category::Constraints, false),
        ("postgres-object-naming", Category::Indexes, true),
        ("postgres-table-shape", Category::Indexes, true),
        ("postgres-finite-text-columns", Category::Triggers, false),
    ] {
        assert_eq!(
            finding(&rule(rule_id), &gap(category)).is_some(),
            expected,
            "{rule_id} {category:?}"
        );
    }
}

#[test]
fn finding_uses_the_configured_message() {
    let mut rule = rule("postgres-column-naming");
    rule.message = Some("custom replay instructions".into());
    let finding = finding(&rule, &gap(Category::Columns)).unwrap();
    assert_eq!(finding.message, "custom replay instructions");
}

#[test]
fn generated_column_writes_only_report_trigger_gaps_when_triggers_are_configured() {
    let generated_rule = rule("postgres-no-generated-column-writes");
    assert!(finding(&generated_rule, &gap(Category::Columns)).is_some());
    assert!(finding(&generated_rule, &gap(Category::Triggers)).is_none());
    assert!(finding(&generated_rule, &gap(Category::Constraints)).is_none());

    let mut trigger_rule = rule("postgres-no-generated-column-writes");
    trigger_rule.options = serde_yaml::from_str("triggerMaintainedColumns: [updated_at]").unwrap();
    assert!(finding(&trigger_rule, &gap(Category::Triggers)).is_some());

    let mut empty_trigger_rule = rule("postgres-no-generated-column-writes");
    empty_trigger_rule.options = serde_yaml::from_str("triggerMaintainedColumns: []").unwrap();
    assert!(finding(&empty_trigger_rule, &gap(Category::Triggers)).is_none());
}

#[test]
fn finding_maps_migration_object_rules_to_their_replay_evidence() {
    for (rule_id, category, expected) in [
        ("postgres-duplicate-function-body", Category::Columns, false),
        (
            "postgres-duplicate-function-body",
            Category::Triggers,
            false,
        ),
        ("postgres-column-requires-trigger", Category::Triggers, true),
        (
            "postgres-column-requires-trigger",
            Category::Partitions,
            true,
        ),
        (
            "postgres-column-requires-trigger",
            Category::Constraints,
            false,
        ),
        ("postgres-materialized-view-shape", Category::Indexes, true),
        (
            "postgres-materialized-view-shape",
            Category::Triggers,
            false,
        ),
        ("postgres-lock-written-rows-only", Category::Triggers, true),
    ] {
        assert_eq!(
            finding(&rule(rule_id), &gap(category)).is_some(),
            expected,
            "{rule_id} {category:?}"
        );
    }
}

#[test]
fn duplicate_function_body_uses_routine_scope_regardless_of_relation_category() {
    let mut applies = gap(Category::Triggers);
    applies.routine_applies = Some(true);
    assert!(finding(&rule("postgres-duplicate-function-body"), &applies).is_some());

    let mut outside = gap(Category::Triggers);
    outside.routine_applies = Some(false);
    assert!(finding(&rule("postgres-duplicate-function-body"), &outside).is_none());

    let mut routine_only = gap(Category::Columns);
    routine_only.routine_applies = Some(true);
    routine_only.routine_only = true;
    assert!(finding(&rule("postgres-duplicate-function-body"), &routine_only).is_some());
    for rule_id in ["postgres-table-shape", "postgres-lock-ordering"] {
        assert!(
            finding(&rule(rule_id), &routine_only).is_none(),
            "{rule_id} must not see a routine-only gap"
        );
    }
}

#[test]
fn finding_evaluates_every_catalog_rule_spec_for_every_category() {
    // The sweep exercises every coverage-requirement arm so no rule's replay
    // mapping is dead code; per-rule expectations live in the focused tests.
    for spec in crate::codebase::rules::catalog_rule::specs::CATALOG_RULE_SPECS {
        for category in Category::ALL {
            let _ = finding(&rule(spec.rule_id), &gap(category));
            let _ = finding(&rule(spec.rule_id), &ordering_gap(category));
        }
    }
}
