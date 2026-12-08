use super::{bind_catalog, unbind_catalog, Projections, Reports};
use crate::codebase::rules::catalog_rule::{catalog_rule_spec, OfflineOutcome};
use crate::config::v2::schema::RuleDef;

pub(super) fn apply_projection(
    effective_rule: &mut RuleDef,
    alternate_rule: &mut RuleDef,
    rule: &RuleDef,
    selected: Option<&str>,
    projections: &mut Projections,
    reports: &mut Reports,
) {
    let spec = catalog_rule_spec(&rule.rule);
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
    } else {
        match (spec.prepare_offline)(effective_rule, rule) {
            OfflineOutcome::Continue { warning } => {
                unbind_catalog(effective_rule);
                if let Some(warning) = warning {
                    reports.warnings.insert(warning.into());
                }
            }
            OfflineOutcome::Skip => {
                effective_rule.enabled = false;
                if alternate_key.is_none() {
                    reports.skipped(&rule.rule);
                }
            }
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

#[cfg(test)]
mod tests;
