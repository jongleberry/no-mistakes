use super::{scan::finding, CompiledOptions, DISJOINT_TARGET_OR, RULE_ID, VACUOUS_NOT_NULL_OR};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::prepared::PreparedSqlFragment;
use crate::codebase::postgres::{
    statements::SqlFactSite, CatalogTable, SchemaCatalog, SqlStatementFileFacts, SqlVerdictStatus,
};
use crate::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::Path;

mod advisory;
mod locations;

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
        if !opts.shapes.disjoint_target_or && !opts.shapes.vacuous_not_null_or {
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

    pub(super) fn check(
        &self,
        file: &str,
        source: Option<&str>,
        statements: &SqlStatementFileFacts,
        fragment: Option<&PreparedSqlFragment>,
    ) -> Vec<(SqlFactSite, RuleFinding)> {
        let mut findings = Vec::new();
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
                let Some(table) = self.catalog.relation(&predicate.table) else {
                    let target = if self.opts.shapes.disjoint_target_or
                        && !predicate.equal_parameter_columns.is_empty()
                    {
                        DISJOINT_TARGET_OR
                    } else if self.opts.shapes.vacuous_not_null_or
                        && !predicate.vacuous_columns.is_empty()
                    {
                        VACUOUS_NOT_NULL_OR
                    } else {
                        continue;
                    };
                    if let Some(source) = source {
                        self.advise(
                            file,
                            source,
                            &locations,
                            target,
                            SqlVerdictStatus::Abstain,
                            format!(
                                "Could not resolve relation {} in the schema catalog.",
                                predicate.table
                            ),
                        );
                    }
                    continue;
                };
                let descendants = self.catalog.has_descendants(&predicate.table);
                let disjoint = self.opts.shapes.disjoint_target_or
                    && !predicate.equal_parameter_columns.is_empty();
                let vacuous =
                    self.opts.shapes.vacuous_not_null_or && !predicate.vacuous_columns.is_empty();
                if let Some(false) = descendants {
                    if disjoint
                        && different_foreign_targets(table, &predicate.equal_parameter_columns)
                    {
                        findings.push((site, finding(
                            file,
                            locations.finding_line,
                            "The same parameter is compared to foreign keys for different tables. Check whether the input is intended to match both relations.",
                            DISJOINT_TARGET_OR,
                        )));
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
                } else if descendants.is_none() {
                    if let Some(source) = source {
                        for target in [
                            disjoint.then_some(DISJOINT_TARGET_OR),
                            vacuous.then_some(VACUOUS_NOT_NULL_OR),
                        ]
                        .into_iter()
                        .flatten()
                        {
                            self.advise(file, source, &locations, target, SqlVerdictStatus::Abstain,
                                format!("Could not verify whether {} has descendants in the schema catalog.", predicate.table));
                        }
                    }
                }
            }
        }
        findings
    }
}

fn different_foreign_targets(table: &CatalogTable, columns: &[String]) -> bool {
    if columns.len() < 2 {
        return false;
    }
    let mut targets = BTreeSet::new();
    for column in columns {
        let mut matching = table.foreign_keys.iter().filter(|key| {
            key.validated && matches!(key.columns.as_slice(), [name] if name == column)
        });
        let Some(key) = matching.next() else {
            return false;
        };
        if matching.any(|other| other.referenced_table != key.referenced_table)
            || !targets.insert(&key.referenced_table)
        {
            return false;
        }
    }
    true
}

fn non_row_type(name: &str) -> bool {
    name.ends_with("[]")
        || matches!(
            name,
            "bigint"
                | "boolean"
                | "bytea"
                | "date"
                | "double precision"
                | "integer"
                | "interval"
                | "inet"
                | "cidr"
                | "json"
                | "jsonb"
                | "numeric"
                | "real"
                | "smallint"
                | "text"
                | "time with time zone"
                | "time without time zone"
                | "timestamp with time zone"
                | "timestamp without time zone"
                | "uuid"
        )
        || parameterized_scalar_type(name)
}

fn parameterized_scalar_type(name: &str) -> bool {
    let dialect = sqlparser::dialect::PostgreSqlDialect {};
    let Ok(mut parser) = sqlparser::parser::Parser::new(&dialect).try_with_sql(name) else {
        return false;
    };
    matches!(
        parser.parse_data_type(),
        Ok(sqlparser::ast::DataType::CharacterVarying(_)
            | sqlparser::ast::DataType::Varchar(_)
            | sqlparser::ast::DataType::Numeric(_)
            | sqlparser::ast::DataType::Time(_, _)
            | sqlparser::ast::DataType::Timestamp(_, _)
            | sqlparser::ast::DataType::Interval { .. })
    ) && parser.peek_token().token == sqlparser::tokenizer::Token::EOF
}
