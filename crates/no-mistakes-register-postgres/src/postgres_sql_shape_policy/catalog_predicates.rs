use super::{scan::finding, CompiledOptions, DISJOINT_TARGET_OR, RULE_ID, VACUOUS_NOT_NULL_OR};
use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::codebase::postgres::prepared::PreparedSqlFragment;
use no_mistakes_core::codebase::postgres::{
    statements::SqlFactSite, CatalogTable, SchemaCatalog, SqlStatementFileFacts, SqlVerdictStatus,
};
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

mod advisory;
use advisory::ShapeAdvice;
mod locations;
mod updated_at_sweep;
mod upsert_overwrites;
use no_mistakes_postgres_engine::sql_shape_policy::non_row_type;
use no_mistakes_postgres_rules::sql_shape_policy::catalog::different_foreign_targets;

pub(super) struct Checks<'a> {
    catalog: &'a SchemaCatalog,
    opts: &'a CompiledOptions,
    facts: &'a dyn SqlFactContext,
    root: &'a Path,
    sources: &'a SourceStore,
}

impl<'a> Checks<'a> {
    pub(super) fn new(
        opts: &'a CompiledOptions,
        facts: &'a dyn SqlFactContext,
        root: &'a Path,
        sources: &'a SourceStore,
    ) -> anyhow::Result<Option<Self>> {
        if !opts.shapes.uses_configured_catalog() || opts.schema_catalog_path.trim().is_empty() {
            return Ok(None);
        }
        let catalog = facts
            .prepared()
            .postgres_schema_catalog(&opts.schema_catalog_path)?;
        Ok(Some(Self {
            catalog,
            opts,
            facts,
            root,
            sources,
        }))
    }

    pub(super) fn catalog(&self) -> &'a SchemaCatalog {
        self.catalog
    }

    pub(super) fn check(
        &self,
        file: &str,
        source: Option<&str>,
        statements: &SqlStatementFileFacts,
        fragment: Option<&PreparedSqlFragment>,
    ) -> Vec<(SqlFactSite, RuleFinding)> {
        if self.opts.shapes.upsert_overwrites_all {
            self.advise_upserts(file, source, statements, fragment);
        }
        let mut findings = Vec::new();
        if self.opts.shapes.updated_at_sweep {
            findings.extend(self.check_updated_at_sweeps(file, source, statements, fragment));
        }
        for (index, select) in statements.selects.iter().enumerate() {
            for (ordinal, predicate) in select.catalog_predicates.iter().enumerate() {
                let site = SqlFactSite::CatalogPredicate(index, ordinal);
                let locations = locations::CatalogSite::new(
                    statements,
                    fragment,
                    &site,
                    predicate.line,
                    source,
                );
                let disjoint = self.opts.shapes.disjoint_target_or
                    && !predicate.equal_parameter_columns.is_empty();
                let vacuous =
                    self.opts.shapes.vacuous_not_null_or && !predicate.vacuous_columns.is_empty();
                let relation = self
                    .catalog
                    .relation(&predicate.table)
                    .map(|table| (table, self.catalog.has_descendants(&predicate.table)));
                match relation {
                    Some((table, Some(false))) => {
                        if disjoint
                            && different_foreign_targets(table, &predicate.equal_parameter_columns)
                        {
                            if predicate.parameter_cast_types.is_empty()
                                || matches!(predicate.parameter_cast_types.as_slice(), [data_type]
                                if !data_type.is_empty()
                                    && predicate.equal_parameter_columns.iter().all(|name| {
                                        table.columns.iter().any(|column| {
                                            column.name == *name && column.data_type == *data_type
                                        })
                                    }))
                            {
                                findings.push((site, finding(
                                file,
                                locations.finding_line,
                                "The same parameter is compared to foreign keys for different tables. Check whether the input is intended to match both relations.",
                                DISJOINT_TARGET_OR,
                                )));
                            } else {
                                self.advise(
                                    file,
                                    source,
                                    &locations,
                                    ShapeAdvice {
                                        subcheck: DISJOINT_TARGET_OR,
                                        status: SqlVerdictStatus::Abstain,
                                        subject: format!("table:{}", predicate.table),
                                        message: "Could not verify that the repeated parameter casts preserve equality.".to_string(),
                                    },
                                );
                            }
                        }
                        if vacuous {
                            self.advise_not_null_or(
                                file,
                                source,
                                &locations,
                                table,
                                &predicate.vacuous_columns,
                            );
                        }
                    }
                    Some((_, Some(true))) => {}
                    unresolved => {
                        let message = if unresolved.is_some() {
                            format!("Could not verify whether {} has descendants in the schema catalog.", predicate.table)
                        } else {
                            format!(
                                "Could not resolve relation {} in the schema catalog.",
                                predicate.table
                            )
                        };
                        for target in [
                            disjoint.then_some(DISJOINT_TARGET_OR),
                            vacuous.then_some(VACUOUS_NOT_NULL_OR),
                        ]
                        .into_iter()
                        .flatten()
                        {
                            self.advise(
                                file,
                                source,
                                &locations,
                                ShapeAdvice {
                                    subcheck: target,
                                    status: SqlVerdictStatus::Abstain,
                                    subject: format!("relation:{}", predicate.table),
                                    message: message.clone(),
                                },
                            );
                        }
                    }
                }
            }
        }
        findings
    }
}
