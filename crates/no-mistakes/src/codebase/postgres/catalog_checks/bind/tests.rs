use super::super::{cache, scope::RuleInput, Projections, Reports};
use super::apply_projection;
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
    assert!(reports.warnings.contains(cache::LOCK_EVIDENCE_WARNING));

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
