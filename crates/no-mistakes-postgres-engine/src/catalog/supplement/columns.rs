use super::table::Comparison;
use crate::catalog::snapshot::SnapshotTable;
use crate::catalog::{normalize_expression, parse_postgres_expression};
use no_mistakes_postgres_sql::{
    idents::pg_quote_ident, SchemaCoverageCategory as Category, SchemaRelation,
};
use sqlparser::ast::{CastKind, Expr, Value};

pub(super) fn merge(
    relation: &SchemaRelation,
    baseline: &mut SnapshotTable,
    candidate: &SnapshotTable,
    context: &mut Comparison<'_>,
) {
    let Some(supplied_columns) = candidate.columns.as_ref() else {
        return;
    };
    if !relation.coverage.columns.is_proven() {
        baseline.columns.clone_from(&candidate.columns);
        return;
    }
    let proven_columns = baseline
        .columns
        .as_ref()
        .expect("proven columns have a static inventory");
    for column in &relation.columns {
        let name = pg_quote_ident(&column.name);
        let name = Some(name.as_str());
        let category = Some(Category::Columns);
        let proven = &proven_columns[&column.name];
        let Some(supplied) = supplied_columns.get(&column.name) else {
            context.record(
                ("column", name),
                category,
                &column.provenance,
                "presence",
                &true,
                &false,
            );
            continue;
        };
        let provenance = &column.provenance;
        let matching_type = equivalent_type(&proven.data_type, &supplied.data_type);
        if !matching_type {
            context.record(
                ("column", name),
                category,
                provenance,
                "dataType",
                &proven.data_type,
                &supplied.data_type,
            );
        }
        context.record(
            ("column", name),
            category,
            provenance,
            "nullable",
            &proven.nullable,
            &supplied.nullable,
        );
        context.record(
            ("column", name),
            category,
            provenance,
            "generated",
            &proven.generated,
            &supplied.generated,
        );
        context.record(
            ("column", name),
            category,
            provenance,
            "identity",
            &proven.identity,
            &supplied.identity,
        );
        context.record(
            ("column", name),
            category,
            provenance,
            "ordinalPosition",
            &proven.ordinal_position,
            &supplied.ordinal_position,
        );
        let provenance = column.comment_provenance.as_ref().unwrap_or(provenance);
        context.record(
            ("column", name),
            category,
            provenance,
            "comment",
            &proven.comment,
            &supplied.comment,
        );
        let provenance = &column.provenance;
        let matching_type = matching_type.then_some(proven.data_type.as_str());
        for (field, known, supplied, data_type) in [
            (
                "defaultExpression",
                &proven.default_expression,
                &supplied.default_expression,
                matching_type,
            ),
            (
                "generatedExpression",
                &proven.generated_expression,
                &supplied.generated_expression,
                None,
            ),
        ] {
            if comparison_expression(known, data_type) != comparison_expression(supplied, data_type)
            {
                context.record(
                    ("column", name),
                    category,
                    provenance,
                    field,
                    known,
                    supplied,
                );
            }
        }
    }
    for name in supplied_columns
        .keys()
        .filter(|name| !proven_columns.contains_key(*name))
    {
        context.record(
            ("column", Some(&pg_quote_ident(name))),
            Some(Category::Columns),
            &relation.provenance,
            "presence",
            &false,
            &true,
        );
    }
}

pub(super) fn equivalent_type(left: &str, right: &str) -> bool {
    left == right
        || (left == "bigint" && right == "pg_catalog.int8")
        || (right == "bigint" && left == "pg_catalog.int8")
}

pub(super) fn expression(value: &Option<String>) -> Option<String> {
    value.as_deref().map(normalize_expression)
}

fn comparison_expression(value: &Option<String>, data_type: Option<&str>) -> Option<String> {
    let value = value.as_deref()?;
    if let Some(literal) = data_type.and_then(|data_type| untyped_default_literal(value, data_type))
    {
        return Some(normalize_expression(&literal.to_string()));
    }
    Some(normalize_expression(value))
}

fn untyped_default_literal(value: &str, column_type: &str) -> Option<Expr> {
    // An explicit cast with a type modifier can truncate where assignment would reject.
    if column_type.contains(['(', '"']) {
        return None;
    }
    let Expr::Cast {
        kind: CastKind::Cast | CastKind::DoubleColon,
        expr,
        data_type,
        format: None,
    } = unwrap_nested(parse_postgres_expression(value)?)
    else {
        return None;
    };
    let literal = unwrap_nested(*expr);
    let cast_type = data_type.to_string();
    (matches!(&literal, Expr::Value(value) if matches!(value.value, Value::SingleQuotedString(_)))
        && cast_type.eq_ignore_ascii_case(column_type))
    .then_some(literal)
}

fn unwrap_nested(mut expr: Expr) -> Expr {
    while let Expr::Nested(inner) = expr {
        expr = *inner;
    }
    expr
}
