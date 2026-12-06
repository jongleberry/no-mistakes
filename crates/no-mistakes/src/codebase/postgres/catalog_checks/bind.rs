use super::{bind_catalog, cache, scope::RuleInput, Projections, Reports};
use crate::config::v2::schema::RuleDef;

pub(super) fn apply_projection(
    effective_rule: &mut RuleDef,
    alternate_rule: &mut RuleDef,
    rule: &RuleDef,
    options: &RuleInput,
    selected: Option<&str>,
    projections: &mut Projections,
    reports: &mut Reports,
) {
    let primary_key = selected.filter(|key| projections.can_bind(key, rule));
    let alternate_key = selected.filter(|key| projections.can_bind_alternate(key, rule));
    if let Some(key) = primary_key {
        bind_catalog(effective_rule, key);
        projections.report_partial_evidence(key, rule, reports);
    } else if rule.rule == "postgres-lock-written-rows-only" {
        bind_catalog(effective_rule, "");
        if cache::missing_lock_rewrite_evidence(rule) {
            reports.warnings.insert(cache::LOCK_EVIDENCE_WARNING.into());
        }
    } else if cache::retain_syntax_shapes(effective_rule) {
        reports.warnings.insert(
            "postgres-sql-shape-policy skipped catalog-dependent shapes because PostgreSQL evidence is unavailable".into(),
        );
    } else if options.can_check_predicates_without_catalog(&rule.rule) {
        effective_rule.options["schemaCatalogPath"] = serde_yaml::Value::String(String::new());
        reports.warnings.insert(
            "postgres-required-predicates used explicit requirements because PostgreSQL catalog evidence is unavailable".into(),
        );
    } else if options.can_check_json_ids_without_catalog(&rule.rule) {
        effective_rule.options["schemaCatalogPath"] = serde_yaml::Value::String(String::new());
        reports.warnings.insert(
            "postgres-json-relation-ids used static key checks because PostgreSQL catalog evidence is unavailable".into(),
        );
    } else {
        effective_rule.enabled = false;
        if alternate_key.is_none() {
            reports.skipped(&rule.rule);
        }
    }
    if let Some(key) = alternate_key {
        alternate_rule.enabled = true;
        bind_catalog(alternate_rule, key);
    }
}

#[cfg(test)]
mod tests;
