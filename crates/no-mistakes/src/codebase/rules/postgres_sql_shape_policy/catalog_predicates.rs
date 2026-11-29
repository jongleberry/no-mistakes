use super::{scan::finding, CompiledOptions, DISJOINT_TARGET_OR, RULE_ID, VACUOUS_NOT_NULL_OR};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::{
    statements::SqlFactSite, CatalogTable, SchemaCatalog, SqlObligationVerdict,
    SqlStatementFileFacts, SqlVerdictStatus,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;

pub(super) struct Checks<'a> {
    catalog: &'a SchemaCatalog,
    opts: &'a CompiledOptions,
    facts: &'a dyn SqlFactContext,
}

impl<'a> Checks<'a> {
    pub(super) fn new(
        opts: &'a CompiledOptions,
        facts: &'a dyn SqlFactContext,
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
        }))
    }

    pub(super) fn check(
        &self,
        file: &str,
        source: Option<&str>,
        statements: &SqlStatementFileFacts,
    ) -> Vec<(SqlFactSite, RuleFinding)> {
        let mut findings = Vec::new();
        for (index, select) in statements.selects.iter().enumerate() {
            for (ordinal, predicate) in select.catalog_predicates.iter().enumerate() {
                let Some(table) = self.catalog.relation(&predicate.table) else {
                    continue;
                };
                let site = SqlFactSite::CatalogPredicate(index, ordinal);
                if self.opts.shapes.disjoint_target_or
                    && different_foreign_targets(table, &predicate.equal_parameter_columns)
                {
                    findings.push((site.clone(), finding(
                        file,
                        predicate.line,
                        "The same parameter is compared to foreign keys for different tables. Keep the comparison whose referenced table matches the input.",
                        DISJOINT_TARGET_OR,
                    )));
                }
                if self.opts.shapes.vacuous_not_null_or
                    && self.catalog.has_descendants(&predicate.table) == Some(false)
                {
                    let location = statements
                        .variant_locations
                        .as_ref()
                        .and_then(|locations| locations.position(site));
                    let line = location.map_or(predicate.line, |position| position.source_line);
                    self.advise_not_null_or(file, source, line, table, &predicate.vacuous_columns);
                }
            }
        }
        findings
    }

    fn advise_not_null_or(
        &self,
        file: &str,
        source: Option<&str>,
        line: usize,
        table: &CatalogTable,
        columns: &[String],
    ) {
        let Some(source) = source else {
            return;
        };
        if crate::codebase::ts_source::matching_disable_directive(
            source,
            Some(line as u32),
            RULE_ID,
        )
        .is_some()
        {
            return;
        }
        for column in columns {
            if !table.columns.iter().any(|entry| {
                entry.name == *column && !entry.nullable && non_row_type(&entry.data_type)
            }) {
                continue;
            }
            let mut starts =
                std::iter::once(0).chain(source.match_indices('\n').map(|(offset, _)| offset + 1));
            let start = starts.nth(line.saturating_sub(1)).unwrap_or(source.len());
            let end = starts.next().unwrap_or(source.len());
            self.facts.record_sql_advisory(SqlObligationVerdict {
                profile: self.opts.embedded.clone(),
                rule: RULE_ID.into(),
                application: None,
                subcheck: VACUOUS_NOT_NULL_OR.into(),
                file: file.into(),
                span: (start as u32, end as u32),
                status: SqlVerdictStatus::Violation,
                advisory: true,
                evidence: None,
                known_prefix: None,
                helper_lines: Vec::new(),
                residual_reasons: vec![format!(
                    "{}.{column} is NOT NULL. Remove its IS NULL arm from the OR predicate.",
                    table.name,
                )],
            });
        }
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
