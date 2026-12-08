use super::super::{scope::RuleInput, Projections, Reports};
use super::{apply_projection, LOCK_EVIDENCE_WARNING};
use crate::config::v2::schema::RuleDef;

#[test]
fn apply_projection_warns_for_lock_rewrite_and_clears_required_predicates_catalog_path() {
    let lock_rule: RuleDef = serde_yaml::from_str(
        "rule: postgres-lock-written-rows-only\noptions:\n  checks:\n    redundant-subquery-lock: error\n",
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
        &RuleInput::default(),
        None,
        &mut projections,
        &mut reports,
    );
    assert!(reports.warnings.contains(LOCK_EVIDENCE_WARNING));

    let pred_rule: RuleDef = serde_yaml::from_str(
        "rule: postgres-required-predicates\noptions:\n  schemaCatalogPath: saved.json\n",
    )
    .unwrap();
    let mut pred_eff = pred_rule.clone();
    let mut pred_alt = pred_rule.clone();
    let options: RuleInput =
        serde_yaml::from_str("schemaCatalogPath: saved.json\npartitionKeys: allow\n").unwrap();
    apply_projection(
        &mut pred_eff,
        &mut pred_alt,
        &pred_rule,
        &options,
        None,
        &mut projections,
        &mut reports,
    );
    assert_eq!(
        pred_eff.options["schemaCatalogPath"],
        serde_yaml::Value::String(String::new())
    );
    assert!(reports.warnings.contains(
        "postgres-required-predicates used explicit requirements because PostgreSQL catalog evidence is unavailable"
    ));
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
    let options: RuleInput = serde_yaml::from_str("schemaCatalogPath: saved.json\n").unwrap();
    apply_projection(
        &mut eff,
        &mut alt,
        &json_rule,
        &options,
        None,
        &mut projections,
        &mut reports,
    );
    assert!(eff.enabled);
    assert_eq!(
        eff.options["schemaCatalogPath"],
        serde_yaml::Value::String(String::new())
    );
    assert!(reports.warnings.contains(
        "postgres-json-relation-ids used static key checks because PostgreSQL catalog evidence is unavailable"
    ));

    let mapped_options: RuleInput =
        serde_yaml::from_str("schemaCatalogPath: saved.json\nfingerprintNamePattern: '^fp_'\n")
            .unwrap();
    let mut mapped_eff = json_rule.clone();
    let mut mapped_alt = json_rule.clone();
    apply_projection(
        &mut mapped_eff,
        &mut mapped_alt,
        &json_rule,
        &mapped_options,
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
    let lock_options: RuleInput = serde_yaml::from_str("schemaCatalogPath: saved.json\n").unwrap();
    apply_projection(
        &mut lock_eff,
        &mut lock_alt,
        &lock_rule,
        &lock_options,
        None,
        &mut projections,
        &mut reports,
    );
    assert!(lock_eff.enabled);
    assert_eq!(
        lock_eff.options["schemaCatalogPath"],
        serde_yaml::Value::String(String::new())
    );
    assert!(reports.warnings.contains(
        "postgres-lock-ordering skipped canonical-key ordering checks because PostgreSQL index evidence is unavailable; keeping SQL-only lock ordering checks"
    ));

    let pred_with_relations: RuleDef = serde_yaml::from_str(
        "rule: postgres-required-predicates\noptions:\n  executorNames: []\n  schemaCatalogPath: saved.json\n  partitionKeys: require\n  relations:\n    - table: deliveries\n      requireColumns: [tenant_id]\n",
    )
    .unwrap();
    let pred_with_relations_opts: RuleInput = pred_with_relations.try_rule_options().unwrap();
    let mut pred_eff = pred_with_relations.clone();
    let mut pred_alt = pred_with_relations.clone();
    apply_projection(
        &mut pred_eff,
        &mut pred_alt,
        &pred_with_relations,
        &pred_with_relations_opts,
        None,
        &mut projections,
        &mut reports,
    );
    assert!(pred_eff.enabled);
    assert_eq!(
        pred_eff.options["partitionKeys"],
        serde_yaml::Value::String("off".into())
    );
    assert_eq!(
        pred_eff.options["schemaCatalogPath"],
        serde_yaml::Value::String(String::new())
    );
    assert!(reports.warnings.contains(
        "postgres-required-predicates skipped partitionKeys checks and used explicit requirements because PostgreSQL catalog evidence is unavailable"
    ));

    let pred_empty: RuleDef = serde_yaml::from_str(
        "rule: postgres-required-predicates\noptions:\n  executorNames: []\n  schemaCatalogPath: saved.json\n  partitionKeys: require\n",
    )
    .unwrap();
    let pred_empty_opts: RuleInput = pred_empty.try_rule_options().unwrap();
    let mut empty_eff = pred_empty.clone();
    let mut empty_alt = pred_empty.clone();
    apply_projection(
        &mut empty_eff,
        &mut empty_alt,
        &pred_empty,
        &pred_empty_opts,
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
