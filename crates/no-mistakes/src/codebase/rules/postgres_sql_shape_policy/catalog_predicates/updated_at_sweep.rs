use super::locations::CatalogSite;
use super::{Checks, PreparedSqlFragment, ShapeAdvice, SqlFactSite, SqlStatementFileFacts};
use crate::codebase::postgres::{SqlVerdictStatus, TriggerColumnWrite};
use crate::codebase::rules::postgres_sql_shape_policy::scan::finding;
use crate::codebase::rules::postgres_sql_shape_policy::{RULE_ID, UPDATED_AT_SWEEP};
use anyhow::{bail, Result};
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(in crate::codebase::rules::postgres_sql_shape_policy) fn compile_updated_at_columns(
    raw: &[String],
) -> Result<Vec<String>> {
    if raw.is_empty() {
        return Ok(vec!["updated_at".to_string()]);
    }
    let mut columns = Vec::new();
    for value in raw {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            bail!("{RULE_ID} option shapeOptions.updatedAtSweep.columns: empty string");
        }
        let col = crate::codebase::postgres::decoded_parts(trimmed)
            .pop()
            .unwrap_or_else(|| trimmed.to_ascii_lowercase());
        if !columns.contains(&col) {
            columns.push(col);
        }
    }
    Ok(columns)
}

impl Checks<'_> {
    pub(super) fn check_updated_at_sweeps(
        &self,
        file: &str,
        source: Option<&str>,
        statements: &SqlStatementFileFacts,
        fragment: Option<&PreparedSqlFragment>,
    ) -> Vec<(SqlFactSite, RuleFinding)> {
        let mut findings = Vec::new();
        for (index, sweep) in statements.range_sweeps.iter().enumerate() {
            let matching: Vec<&str> = self
                .opts
                .iteration
                .updated_at_columns
                .iter()
                .map(String::as_str)
                .filter(|col| {
                    sweep.opaque_columns.iter().any(|c| c == col)
                        || sweep.range_columns.iter().any(|c| c == col)
                        || sweep.order_columns.iter().any(|c| c == col)
                        || sweep.unqualified_columns.iter().any(|c| c == col)
                        || sweep
                            .schema_qualified_columns
                            .iter()
                            .any(|(_, c)| c == col)
                })
                .collect();
            if matching.is_empty() {
                continue;
            }
            let site = SqlFactSite::RangeSweep(index);
            let locations = CatalogSite::new(statements, fragment, &site, sweep.line, source);
            if sweep.has_column_aliases {
                self.advise(
                    file,
                    source,
                    &locations,
                    ShapeAdvice {
                        subcheck: UPDATED_AT_SWEEP,
                        status: SqlVerdictStatus::Abstain,
                        subject: format!("relation:{}", sweep.table),
                        message: format!(
                            "Could not map positional column aliases on {} to catalog columns.",
                            sweep.table
                        ),
                    },
                );
                continue;
            }
            let Some(table) = self.catalog.relation(&sweep.table) else {
                self.advise(
                    file,
                    source,
                    &locations,
                    ShapeAdvice {
                        subcheck: UPDATED_AT_SWEEP,
                        status: SqlVerdictStatus::Abstain,
                        subject: format!("relation:{}", sweep.table),
                        message: format!(
                            "Could not resolve relation {} in the schema catalog.",
                            sweep.table
                        ),
                    },
                );
                continue;
            };
            for column in matching {
                let direct = sweep.range_columns.iter().any(|c| c == column)
                    || sweep.order_columns.iter().any(|c| c == column)
                    || sweep.unqualified_columns.iter().any(|c| c == column);
                let schema_qualified = sweep
                    .schema_qualified_columns
                    .iter()
                    .any(|(_, c)| c == column);
                let opaque_only = !direct && !schema_qualified;
                if !direct && !opaque_only {
                    let schemas: Vec<&str> = sweep
                        .schema_qualified_columns
                        .iter()
                        .filter(|(_, c)| c == column)
                        .map(|(schema, _)| schema.as_str())
                        .collect();
                    let verified = schemas.iter().any(|schema| {
                        self.catalog
                            .same_relation(&format!("{schema}.{}", sweep.table), &table.name)
                    });
                    if !verified {
                        let bare_fallback = self.catalog.declared_schema().is_none()
                            && schemas.iter().any(|schema| {
                                self.catalog
                                    .relation(&format!("{schema}.{}", sweep.table))
                                    .is_some_and(|qualified| std::ptr::eq(qualified, table))
                            });
                        if bare_fallback {
                            self.advise(
                                file,
                                source,
                                &locations,
                                ShapeAdvice {
                                    subcheck: UPDATED_AT_SWEEP,
                                    status: SqlVerdictStatus::Abstain,
                                    subject: format!("column:{}.{column}", table.name),
                                    message: format!(
                                        "Could not verify schema qualifier for {} against bare catalog entry {}.",
                                        sweep.table, table.name
                                    ),
                                },
                            );
                        }
                        continue;
                    }
                }
                match self.catalog.before_update_column_write(table, column) {
                    TriggerColumnWrite::None => {}
                    TriggerColumnWrite::Unanalyzable(trigger_name) => self.advise(
                        file,
                        source,
                        &locations,
                        ShapeAdvice {
                            subcheck: UPDATED_AT_SWEEP,
                            status: SqlVerdictStatus::Abstain,
                            subject: format!("column:{}.{column}", table.name),
                            message: format!(
                                "Could not analyze BEFORE UPDATE trigger `{trigger_name}` on {} (function missing from the schema catalog, not PL/pgSQL, body not parseable, or it writes NEW in a form this check cannot read), so it is unknown whether it maintains `{column}`.",
                                table.name
                            ),
                        },
                    ),
                    TriggerColumnWrite::Maintained(trigger_name) if opaque_only => self.advise(
                        file,
                        source,
                        &locations,
                        ShapeAdvice {
                            subcheck: UPDATED_AT_SWEEP,
                            status: SqlVerdictStatus::Abstain,
                            subject: format!("column:{}.{column}", table.name),
                            message: format!(
                                "Could not read how this sweep on {} uses `{column}` (wrapped in a function, cast, or arithmetic), and trigger `{trigger_name}` maintains it, so it is unknown whether the sweep keys on it. Compare the bare column (`{column} > $1`) so the check can judge it.",
                                table.name
                            ),
                        },
                    ),
                    TriggerColumnWrite::Maintained(trigger_name) => findings.push((
                        site.clone(),
                        finding(
                            file,
                            locations.finding_line,
                            &format!(
                                "sweeps {} using trigger-maintained column `{column}` (maintained by trigger `{trigger_name}`); updates move rows past or back into the sweep. Key the sweep on an immutable column (such as `id` or `created_at`) or a dedicated work-item/lease column, or add a reasoned suppression directive if this is an idempotent repair sweep.",
                                table.name
                            ),
                            UPDATED_AT_SWEEP,
                        ),
                    )),
                }
            }
        }
        findings
    }
}
