use super::{bind_catalog, unbind_catalog, Projections, Reports};
use crate::codebase::rules::catalog_rule::{
    catalog_rule_spec, CatalogCoverageRequirement, OfflineOutcome,
};
use crate::config::v2::{schema::RuleDef, Unanalyzable};
use no_mistakes_postgres_engine::SchemaCoverageCategory;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) struct SchemaGapPolicy<'a> {
    pub unanalyzable: Unanalyzable,
    pub findings: &'a mut Vec<RuleFinding>,
}

pub(super) fn apply_projection(
    effective_rule: &mut RuleDef,
    alternate_rule: &mut RuleDef,
    rule: &RuleDef,
    schema_gap: SchemaGapPolicy<'_>,
    selected: Option<&str>,
    projections: &mut Projections,
    reports: &mut Reports,
) {
    let spec = catalog_rule_spec(&rule.rule);
    let schema_gaps = selected
        .map(|key| {
            projections
                .schema_gaps(key)
                .iter()
                .filter(|gap| relevant_gap(spec.coverage, rule, gap))
                .cloned()
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let fail_closed = !schema_gaps.is_empty() && schema_gap.unanalyzable == Unanalyzable::Error;
    if !schema_gaps.is_empty() && schema_gap.unanalyzable != Unanalyzable::Ignore {
        if fail_closed {
            for gap in &schema_gaps {
                reports.errors.insert(format!(
                    "Error: {}:{}: PostgreSQL schema statement could not be analyzed for {} ({}); unanalyzable: error withholds static schema evidence instead of checking a partial catalog",
                    gap.file, gap.line, rule.rule, gap.reason
                ));
            }
        } else {
            for gap in &schema_gaps {
                schema_gap.findings.push(RuleFinding {
                    causes: Vec::new(),
                    rule: rule.rule.clone(),
                    file: gap.file.clone(),
                    line: gap.line.max(1),
                    message: rule.message.clone().unwrap_or_else(|| {
                        format!(
                            "{}:{}: PostgreSQL schema statement could not be analyzed for {} ({}). For an intentional statement, use `-- no-mistakes-disable-next-line {}: reason`, or set options.unanalyzable to ignore",
                            gap.file, gap.line, rule.rule, gap.reason, rule.rule
                        )
                    }),
                    import: None,
                    target: Some("unanalyzable".into()),
                    uncovered_lines: Vec::new(),
                });
            }
        }
    }
    let primary_key = selected.filter(|key| !fail_closed && projections.can_bind(key, rule));
    let fallback_key = (primary_key.is_none() && !fail_closed)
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
    } else if fail_closed {
        effective_rule.enabled = false;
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

fn relevant_gap(
    coverage: CatalogCoverageRequirement,
    rule: &RuleDef,
    gap: &no_mistakes_postgres_engine::OpaqueSchemaStatement,
) -> bool {
    use SchemaCoverageCategory as Category;
    let affected = |categories: &[Category]| {
        categories
            .iter()
            .any(|category| gap.categories.contains(category))
    };
    match coverage {
        CatalogCoverageRequirement::Complete | CatalogCoverageRequirement::Ordering => true,
        CatalogCoverageRequirement::CompleteColumnsAndPartitions => {
            affected(&[Category::Columns, Category::Partitions])
        }
        CatalogCoverageRequirement::SupplementalKeys => {
            affected(&[Category::Columns, Category::Constraints, Category::Indexes])
        }
        CatalogCoverageRequirement::LocalColumnsUnlessForeignKeys => {
            affected(&[Category::Columns, Category::Partitions])
                || (rule.options.get("foreignKeys").is_some() && affected(&[Category::Constraints]))
        }
        CatalogCoverageRequirement::UsableIndexes => affected(&[Category::Indexes]),
    }
}

pub(super) fn warn_missing_function_inventory(
    rule: &RuleDef,
    static_only: bool,
    reports: &mut Reports,
) {
    if static_only
        && rule.rule == "postgres-object-naming"
        && rule.options.get("patterns").is_some_and(|patterns| {
            patterns.get("function").is_some() || patterns.get("triggerFunction").is_some()
        })
    {
        reports.warnings.insert("postgres-object-naming cannot inspect function names from migration replay; supply --connection-env (connectionEnv in the Node API) or schemaCatalogPath".into());
    }
}

#[cfg(test)]
mod tests;
