use super::super::constraints::split_check_definition;
use crate::catalog::partition::parse_partition_key;
use crate::catalog::snapshot::SnapshotPartition;
use crate::catalog::{parse_postgres_expression, PartitionKeyElement};
use no_mistakes_postgres_sql::erased_visit_fn::visit_expressions;
use no_mistakes_postgres_sql::idents::ident_key;
use sqlparser::ast::Expr;
use std::collections::BTreeSet;
use std::ops::ControlFlow;

pub(super) fn check_referenced_columns(definition: &str) -> Option<BTreeSet<String>> {
    let (expr, _) = split_check_definition(definition);
    let parsed = parse_postgres_expression(expr)?;
    let mut columns = BTreeSet::new();
    collect_columns(&parsed, &mut columns);
    Some(columns)
}

pub(super) fn partition_references_skipped(
    partition: &SnapshotPartition,
    skipped_columns: &BTreeSet<String>,
) -> bool {
    let Ok(parsed) = parse_partition_key(&partition.key) else {
        return true;
    };
    parsed.elements.iter().any(|element| match element {
        PartitionKeyElement::Column(column) => skipped_columns.contains(column),
        PartitionKeyElement::Expression(expression) => {
            let Some(parsed_expr) = parse_postgres_expression(expression) else {
                return true;
            };
            let mut columns = BTreeSet::new();
            collect_columns(&parsed_expr, &mut columns);
            columns
                .iter()
                .any(|column| skipped_columns.contains(column))
        }
    })
}

fn collect_columns(expression: &Expr, columns: &mut BTreeSet<String>) {
    let _ = visit_expressions(expression, |child| {
        match child {
            Expr::Identifier(ident) => {
                columns.insert(ident_key(ident));
            }
            Expr::CompoundIdentifier(parts) => {
                if let Some(last) = parts.last() {
                    columns.insert(ident_key(last));
                }
            }
            _ => {}
        }
        ControlFlow::<()>::Continue(())
    });
}
