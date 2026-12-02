use no_mistakes_postgres_sql::erased_visit_fn::{visit_expressions};
use super::super::evaluate::{check_qualifiers, names_column};
use super::RULE_ID;
use crate::codebase::postgres::{CatalogTable, SchemaCatalog, TriggerEvent, TriggerTiming};
use anyhow::{ensure, Result};
use serde::Deserialize;
use sqlparser::ast::{TableConstraint};
use sqlparser::{dialect::PostgreSqlDialect, parser::Parser, tokenizer::Token};
use std::ops::ControlFlow;

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub(super) enum Evidence {
    UniqueIndex { name: String },
    Check { name: String },
    TriggerCap { name: String },
}

impl Evidence {
    pub(super) fn verify(
        &self,
        key: &str,
        catalog: &SchemaCatalog,
        table: &CatalogTable,
        column: &str,
    ) -> Result<()> {
        let (kind, name, valid) = match self {
            Self::UniqueIndex { name } => (
                "unique-index",
                name,
                table.indexes.iter().any(|index| {
                    &index.name == name
                        && (index.unique || index.primary)
                        && index.valid
                        && index.ready
                        && index.live
                        && index.immediate
                        && index.predicate.is_none()
                        && index.access_method == "btree"
                        && matches!(&index.keys[..], [key] if key.ordering_supported && key.column.as_deref() == Some(column))
                }),
            ),
            Self::Check { name } => (
                "check",
                name,
                table.check_constraints.iter().any(|check| {
                    &check.name == name
                        && check.validated
                        && check_references(&check.definition, column, &check_qualifiers(catalog, table))
                }),
            ),
            Self::TriggerCap { name } => (
                "trigger-cap",
                name,
                table.triggers.iter().any(|trigger| {
                    &trigger.name == name
                        && trigger.for_each_row
                        && trigger.timing == TriggerTiming::Before
                        && trigger.events.contains(&TriggerEvent::Insert)
                        && trigger.when.is_none()
                }),
            ),
        };
        ensure!(
            valid,
            "{RULE_ID} option columnBounds: {key} cannot verify {kind} evidence {name:?} on table {}",
            table.name
        );
        Ok(())
    }
}

fn check_references(definition: &str, column: &str, qualifiers: &[Vec<String>]) -> bool {
    let Ok(mut parser) = Parser::new(&PostgreSqlDialect {}).try_with_sql(definition) else {
        return false;
    };
    let Ok(Some(TableConstraint::Check(check))) = parser.parse_optional_table_constraint() else {
        return false;
    };
    if parser.peek_token().token != Token::EOF || check.enforced == Some(false) {
        return false;
    }
    visit_expressions(&check.expr, |expression| {
        if names_column(expression, column, qualifiers) {
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    })
    .is_break()
}
