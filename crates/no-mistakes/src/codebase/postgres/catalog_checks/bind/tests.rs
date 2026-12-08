use super::super::{scope::RuleInput, Projections, Reports};
use crate::config::v2::{schema::RuleDef, Unanalyzable};

fn apply_projection(
    effective_rule: &mut RuleDef,
    alternate_rule: &mut RuleDef,
    rule: &RuleDef,
    selected: Option<&str>,
    projections: &mut Projections,
    reports: &mut Reports,
) {
    let mut findings = Vec::new();
    super::apply_projection(
        effective_rule,
        alternate_rule,
        rule,
        super::SchemaGapPolicy {
            unanalyzable: Unanalyzable::Report,
            findings: &mut findings,
        },
        selected,
        projections,
        reports,
    );
}

#[test]
fn apply_projection_warns_for_lock_rewrite_and_unbinds_catalog_for_offline_rules() {
    let lock_rule: RuleDef = serde_yaml::from_str(
        "rule: postgres-lock-written-rows-only\noptions:\n  schemaCatalogPath: saved.json\n  checks:\n    redundant-subquery-lock: error\n",
    )
    .unwrap();
    let mut lock_eff = lock_rule.clone();
    let mut lock_alt = lock_rule.clone();
    let mut projections = Projections::default();
    let mut reports = Reports::default();
    apply_projection(
        &mut lock_eff,
        &mut lock_alt,
        &lock_rule,
        None,
        &mut projections,
        &mut reports,
    );
    assert!(lock_eff.enabled);
    assert!(lock_eff.options.get("schemaCatalogPath").is_none());
    assert!(reports.warnings.contains(
        "postgres-lock-written-rows-only skipped enabled rewrite checks because PostgreSQL row-security evidence is unavailable; supply --connection-env or schemaCatalogPath"
    ));

    let pred_rule: RuleDef = serde_yaml::from_str(
        "rule: postgres-required-predicates\noptions:\n  schemaCatalogPath: saved.json\n  partitionKeys: allow\n",
    )
    .unwrap();
    let mut pred_eff = pred_rule.clone();
    let mut pred_alt = pred_rule.clone();
    apply_projection(
        &mut pred_eff,
        &mut pred_alt,
        &pred_rule,
        None,
        &mut projections,
        &mut reports,
    );
    assert!(pred_eff.enabled);
    assert!(pred_eff.options.get("schemaCatalogPath").is_none());
    assert!(reports.warnings.contains(
        "postgres-required-predicates used explicit requirements because PostgreSQL catalog evidence is unavailable"
    ));

    let req_pred: RuleDef = serde_yaml::from_str(
        "rule: postgres-required-predicates\noptions:\n  schemaCatalogPath: saved.json\n  partitionKeys: require\n",
    )
    .unwrap();
    let mut req_eff = req_pred.clone();
    let mut req_alt = req_pred.clone();
    apply_projection(
        &mut req_eff,
        &mut req_alt,
        &req_pred,
        None,
        &mut projections,
        &mut reports,
    );
    assert!(!req_eff.enabled);
}

#[test]
fn apply_projection_keeps_catalog_independent_json_relation_ids_and_scope_uses_unlocked_include() {
    let json_rule: RuleDef = serde_yaml::from_str(
        "rule: postgres-json-relation-ids\noptions:\n  schemaCatalogPath: saved.json\n  idKeyPattern: 'Id$'\n",
    )
    .unwrap();
    let mut eff = json_rule.clone();
    let mut alt = json_rule.clone();
    let mut projections = Projections::default();
    let mut reports = Reports::default();
    apply_projection(
        &mut eff,
        &mut alt,
        &json_rule,
        None,
        &mut projections,
        &mut reports,
    );
    assert!(eff.enabled);
    assert!(eff.options.get("schemaCatalogPath").is_none());
    assert!(reports.warnings.contains(
        "postgres-json-relation-ids used static key checks because PostgreSQL catalog evidence is unavailable"
    ));

    let mapped_json: RuleDef = serde_yaml::from_str(
        "rule: postgres-json-relation-ids\noptions:\n  schemaCatalogPath: saved.json\n  fingerprintNamePattern: '^fp_'\n",
    )
    .unwrap();
    let mut mapped_eff = mapped_json.clone();
    let mut mapped_alt = mapped_json.clone();
    apply_projection(
        &mut mapped_eff,
        &mut mapped_alt,
        &mapped_json,
        None,
        &mut projections,
        &mut reports,
    );
    assert!(!mapped_eff.enabled);

    let query_rule: RuleDef = serde_yaml::from_str(
        "rule: postgres-required-predicates\noptions:\n  sqlInclude:\n    - queries/*.sql\n",
    )
    .unwrap();
    let unlocked_input: RuleInput =
        serde_yaml::from_str("sqlInclude:\n  - queries/*.sql\n").unwrap();
    let mut config = crate::config::v2::NoMistakesConfig::default();
    config.postgres_catalog.sql_include = vec!["db/migrations/*.sql".to_string()];
    let patterns = super::super::scope::migration_scope(&config, &query_rule, &unlocked_input);
    assert_eq!(patterns, vec!["db/migrations/*.sql".to_string()]);
}

#[test]
fn apply_projection_keeps_sql_only_lock_ordering_and_downgrades_partition_keys_with_relations() {
    let lock_rule: RuleDef = serde_yaml::from_str(
        "rule: postgres-lock-ordering\noptions:\n  schemaCatalogPath: saved.json\n",
    )
    .unwrap();
    let mut lock_eff = lock_rule.clone();
    let mut lock_alt = lock_rule.clone();
    let mut projections = Projections::default();
    let mut reports = Reports::default();
    apply_projection(
        &mut lock_eff,
        &mut lock_alt,
        &lock_rule,
        None,
        &mut projections,
        &mut reports,
    );
    assert!(lock_eff.enabled);
    assert!(lock_eff.options.get("schemaCatalogPath").is_none());
    assert!(reports.warnings.contains(
        "postgres-lock-ordering skipped canonical-key ordering checks because PostgreSQL index evidence is unavailable; keeping SQL-only lock ordering checks"
    ));

    let pred_with_relations: RuleDef = serde_yaml::from_str(
        "rule: postgres-required-predicates\noptions:\n  executorNames: []\n  schemaCatalogPath: saved.json\n  partitionKeys: require\n  relations:\n    - table: deliveries\n      requireColumns: [tenant_id]\n",
    )
    .unwrap();
    let mut pred_eff = pred_with_relations.clone();
    let mut pred_alt = pred_with_relations.clone();
    apply_projection(
        &mut pred_eff,
        &mut pred_alt,
        &pred_with_relations,
        None,
        &mut projections,
        &mut reports,
    );
    assert!(pred_eff.enabled);
    assert_eq!(
        pred_eff.options["partitionKeys"],
        serde_yaml::Value::String("off".into())
    );
    assert!(pred_eff.options.get("schemaCatalogPath").is_none());
    assert!(reports.warnings.contains(
        "postgres-required-predicates skipped partitionKeys checks and used explicit requirements because PostgreSQL catalog evidence is unavailable"
    ));

    let pred_empty: RuleDef = serde_yaml::from_str(
        "rule: postgres-required-predicates\noptions:\n  executorNames: []\n  schemaCatalogPath: saved.json\n  partitionKeys: require\n",
    )
    .unwrap();
    let mut empty_eff = pred_empty.clone();
    let mut empty_alt = pred_empty.clone();
    apply_projection(
        &mut empty_eff,
        &mut empty_alt,
        &pred_empty,
        None,
        &mut projections,
        &mut reports,
    );
    assert!(!empty_eff.enabled);
    assert!(reports
        .warnings
        .iter()
        .any(|warning| { warning.starts_with("Skipped postgres-required-predicates:") }));
}

#[test]
fn apply_projection_handles_sql_shape_policy_lock_without_rewrites_and_catalog_required_rules() {
    let shape_rule: RuleDef = serde_yaml::from_str(
        "rule: postgres-sql-shape-policy\noptions:\n  schemaCatalogPath: saved.json\n  bannedShapes: [union-arm-per-item, disjoint-target-or]\n",
    )
    .unwrap();
    let mut shape_eff = shape_rule.clone();
    let mut shape_alt = shape_rule.clone();
    let mut projections = Projections::default();
    let mut reports = Reports::default();
    apply_projection(
        &mut shape_eff,
        &mut shape_alt,
        &shape_rule,
        None,
        &mut projections,
        &mut reports,
    );
    assert!(shape_eff.enabled);
    assert!(shape_eff.options.get("schemaCatalogPath").is_none());
    assert_eq!(
        shape_eff.options["bannedShapes"],
        serde_yaml::from_str::<serde_yaml::Value>("[union-arm-per-item]").unwrap()
    );
    assert!(reports.warnings.contains(
        "postgres-sql-shape-policy skipped catalog-dependent shapes because PostgreSQL evidence is unavailable"
    ));

    let quiet_lock: RuleDef = serde_yaml::from_str(
        "rule: postgres-lock-written-rows-only\noptions:\n  schemaCatalogPath: saved.json\n",
    )
    .unwrap();
    let mut lock_eff = quiet_lock.clone();
    let mut lock_alt = quiet_lock.clone();
    let mut lock_reports = Reports::default();
    apply_projection(
        &mut lock_eff,
        &mut lock_alt,
        &quiet_lock,
        None,
        &mut projections,
        &mut lock_reports,
    );
    assert!(lock_eff.enabled);
    assert!(lock_eff.options.get("schemaCatalogPath").is_none());
    assert!(lock_reports.warnings.is_empty());

    let table_rule: RuleDef = serde_yaml::from_str(
        "rule: postgres-table-shape\noptions:\n  schemaCatalogPath: saved.json\n",
    )
    .unwrap();
    let mut table_eff = table_rule.clone();
    let mut table_alt = table_rule.clone();
    let mut table_reports = Reports::default();
    apply_projection(
        &mut table_eff,
        &mut table_alt,
        &table_rule,
        None,
        &mut projections,
        &mut table_reports,
    );
    assert!(!table_eff.enabled);
    assert!(table_reports
        .warnings
        .iter()
        .any(|warning| warning.contains("Skipped postgres-table-shape:")));
}

#[test]
fn relevant_gap_matches_only_the_catalog_categories_a_rule_requires() {
    use crate::codebase::rules::catalog_rule::CatalogCoverageRequirement;
    use no_mistakes_postgres_engine::{OpaqueSchemaStatement, SchemaCoverageCategory as Category};

    let gap = |categories: Vec<Category>| OpaqueSchemaStatement {
        file: "01.sql".into(),
        line: 1,
        reason: "unknown".into(),
        target: None,
        categories,
    };
    let rule = |options: &str| {
        serde_yaml::from_str::<RuleDef>(&format!(
            "rule: postgres-column-naming\noptions:\n{options}"
        ))
        .unwrap()
    };
    let columns = gap(vec![Category::Columns]);
    let constraints = gap(vec![Category::Constraints]);
    let indexes = gap(vec![Category::Indexes]);
    let partitions = gap(vec![Category::Partitions]);

    assert!(super::relevant_gap(
        CatalogCoverageRequirement::Complete,
        &rule(""),
        &partitions
    ));
    assert!(super::relevant_gap(
        CatalogCoverageRequirement::Ordering,
        &rule(""),
        &constraints
    ));
    assert!(super::relevant_gap(
        CatalogCoverageRequirement::CompleteColumnsAndPartitions,
        &rule(""),
        &partitions
    ));
    assert!(!super::relevant_gap(
        CatalogCoverageRequirement::CompleteColumnsAndPartitions,
        &rule(""),
        &indexes
    ));
    assert!(super::relevant_gap(
        CatalogCoverageRequirement::SupplementalKeys,
        &rule(""),
        &constraints
    ));
    assert!(!super::relevant_gap(
        CatalogCoverageRequirement::SupplementalKeys,
        &rule(""),
        &partitions
    ));
    assert!(super::relevant_gap(
        CatalogCoverageRequirement::LocalColumnsUnlessForeignKeys,
        &rule(""),
        &columns
    ));
    assert!(super::relevant_gap(
        CatalogCoverageRequirement::LocalColumnsUnlessForeignKeys,
        &rule(""),
        &partitions
    ));
    assert!(!super::relevant_gap(
        CatalogCoverageRequirement::LocalColumnsUnlessForeignKeys,
        &rule(""),
        &constraints
    ));
    assert!(super::relevant_gap(
        CatalogCoverageRequirement::LocalColumnsUnlessForeignKeys,
        &rule("  foreignKeys:\n    pattern: id\n"),
        &constraints
    ));
    assert!(super::relevant_gap(
        CatalogCoverageRequirement::UsableIndexes,
        &rule(""),
        &indexes
    ));
    assert!(!super::relevant_gap(
        CatalogCoverageRequirement::UsableIndexes,
        &rule(""),
        &columns
    ));
}
