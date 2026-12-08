use super::{bind_catalog, scope::RuleInput, Projections, Reports};
use crate::config::v2::schema::RuleDef;

pub(super) const LOCK_EVIDENCE_WARNING: &str = "postgres-lock-written-rows-only skipped enabled rewrite checks because PostgreSQL row-security evidence is unavailable; supply --connection-env or schemaCatalogPath";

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
    let fallback_key = primary_key
        .is_none()
        .then(|| selected.and_then(|key| projections.can_bind_fallback(key, rule)))
        .flatten();
    let alternate_key = selected.filter(|key| projections.can_bind_alternate(key, rule));
    if let Some(key) = primary_key {
        bind_catalog(effective_rule, key);
        projections.report_partial_evidence(key, rule, reports);
    } else if let Some(key) = fallback_key.as_deref() {
        bind_catalog(effective_rule, key);
        projections.report_partial_evidence(key, rule, reports);
        reports.warnings.insert(format!(
            "{} checked catalogued PostgreSQL objects and skipped uncatalogued migration objects; regenerate the schema catalog or supply --connection-env",
            rule.rule
        ));
    } else if rule.rule == "postgres-lock-written-rows-only" {
        bind_catalog(effective_rule, "");
        if missing_lock_rewrite_evidence(rule) {
            reports.warnings.insert(LOCK_EVIDENCE_WARNING.into());
        }
    } else if rule.rule == "postgres-lock-ordering" {
        bind_catalog(effective_rule, "");
        reports.warnings.insert(
            "postgres-lock-ordering skipped canonical-key ordering checks because PostgreSQL index evidence is unavailable; keeping SQL-only lock ordering checks".into(),
        );
    } else if retain_syntax_shapes(effective_rule) {
        reports.warnings.insert(
            "postgres-sql-shape-policy skipped catalog-dependent shapes because PostgreSQL evidence is unavailable".into(),
        );
    } else if options.can_check_predicates_without_catalog(&rule.rule) {
        bind_catalog(effective_rule, "");
        if options.partition_keys == "require" {
            effective_rule.options["partitionKeys"] = serde_yaml::Value::String("off".into());
            reports.warnings.insert(
                "postgres-required-predicates skipped partitionKeys checks and used explicit requirements because PostgreSQL catalog evidence is unavailable".into(),
            );
        } else {
            reports.warnings.insert(
                "postgres-required-predicates used explicit requirements because PostgreSQL catalog evidence is unavailable".into(),
            );
        }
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
        projections.report_alternate_partial_evidence(key, rule, reports);
    } else if (primary_key.is_some() || fallback_key.is_some())
        && selected.is_some_and(|key| projections.has_alternate(key))
    {
        reports.skipped_database_side(&rule.rule);
    }
}

fn retain_syntax_shapes(rule: &mut RuleDef) -> bool {
    if rule.rule != "postgres-sql-shape-policy" {
        return false;
    }
    let Some(shapes) = rule
        .options
        .get("bannedShapes")
        .and_then(serde_yaml::Value::as_sequence)
    else {
        return false;
    };
    let shapes: Vec<_> = shapes
        .iter()
        .filter(|shape| {
            shape.as_str().is_some_and(|shape| {
                !crate::codebase::rules::postgres_sql_shape_policy::catalog_shapes_configured(&[
                    shape.to_owned(),
                ])
            })
        })
        .cloned()
        .collect();
    if shapes.is_empty() {
        return false;
    }
    rule.options["bannedShapes"] = serde_yaml::Value::Sequence(shapes);
    rule.options["schemaCatalogPath"] = serde_yaml::Value::String(String::new());
    true
}

pub(super) fn missing_lock_rewrite_evidence(rule: &RuleDef) -> bool {
    rule.rule == "postgres-lock-written-rows-only"
        && rule.options.get("checks").is_some_and(|checks| {
            ["redundant-subquery-lock", "prelock-to-read-prior-value"]
                .iter()
                .any(|name| {
                    checks
                        .get(*name)
                        .and_then(serde_yaml::Value::as_str)
                        .is_some_and(|mode| mode != "ignore")
                })
        })
}

#[cfg(test)]
mod tests;
