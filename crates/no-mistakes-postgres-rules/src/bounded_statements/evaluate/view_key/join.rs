use super::projection::qualified_column;
use super::Shape;
use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_sql::idents::{
    ident_key, object_name_ident, object_name_key, unwrap_expr,
};
use sqlparser::ast::{
    BinaryOperator, Expr, Join, JoinConstraint, JoinOperator, ObjectName, ObjectNamePart,
    TableAlias, TableFactor, Value,
};

pub(super) fn plain_table(factor: &TableFactor) -> Option<(String, Vec<String>)> {
    let TableFactor::Table {
        name,
        alias,
        args: None,
        with_hints,
        version: None,
        with_ordinality: false,
        partitions,
        json_path: None,
        sample: None,
        index_directives,
        inheritance: None,
    } = factor
    else {
        return None;
    };
    if !with_hints.is_empty()
        || !partitions.is_empty()
        || !index_directives.is_empty()
        || alias
            .as_ref()
            .is_some_and(|alias| !alias.columns.is_empty() || alias.at.is_some())
        || name
            .0
            .iter()
            .any(|part| !matches!(part, ObjectNamePart::Identifier(_)))
    {
        return None;
    }
    let key = object_name_key(name);
    (!key.is_empty()).then(|| (key, qualifiers(name, alias.as_ref())))
}

fn qualifiers(name: &ObjectName, alias: Option<&TableAlias>) -> Vec<String> {
    let mut names = Vec::new();
    if let Some(ident) = object_name_ident(name) {
        names.push(ident_key(ident));
    }
    if let Some(alias) = alias {
        names.push(ident_key(&alias.name));
    }
    names
}

/// The qualifiers of the joined tables for `Shape::Wide` (empty for other
/// shapes), when no join can give a base row twice.
pub(super) fn joined_tables(
    joins: &[Join],
    base_quals: &[String],
    catalog: &SchemaCatalog,
    shape: Shape,
) -> Option<Vec<String>> {
    // The tables with at most one row for each base row: an `ON` may compare against them.
    let mut anchors = base_quals.to_vec();
    for join in joins {
        let mut quals = preserves_rows(join, &anchors, catalog, shape)?;
        if shape == Shape::Wide {
            if quals.iter().any(|qual| anchors.contains(qual)) {
                return None;
            }
            anchors.append(&mut quals);
        }
    }
    Some(anchors.split_off(base_quals.len()))
}

fn preserves_rows(
    join: &Join,
    anchor_quals: &[String],
    catalog: &SchemaCatalog,
    shape: Shape,
) -> Option<Vec<String>> {
    if join.global {
        return None;
    }
    let constraint = match &join.join_operator {
        JoinOperator::Left(constraint) | JoinOperator::LeftOuter(constraint) => constraint,
        // An inner join may drop rows, so it keeps a key and not every row.
        JoinOperator::Join(constraint) | JoinOperator::Inner(constraint)
            if shape == Shape::Wide =>
        {
            constraint
        }
        _ => return None,
    };
    let JoinConstraint::On(expr) = constraint else {
        return None;
    };
    let (name, mut quals) = plain_table(&join.relation)?;
    let strict = shape != Shape::Reportable;
    if strict {
        // An alias hides the table name, so an unaliased base table cannot satisfy this join's key.
        quals.drain(..quals.len().saturating_sub(1));
    }
    if catalog.view_relation(&name).is_some()
        || (strict && catalog.has_inheritance_descendants(&name))
    {
        return None;
    }
    // Equality on every column of an unconditional unique key matches at most
    // one row, including for nullable keys because ordinary equality rejects NULL.
    let unique = catalog
        .unique_keys_for_scan(&name, !strict)
        .iter()
        .any(|key| {
            let mut matched = Vec::new();
            !key.is_empty()
                && equalities(expr, &quals, anchor_quals, key, &mut matched)
                && key.iter().all(|column| matched.contains(column))
        });
    unique.then_some(quals)
}

fn equalities(
    expr: &Expr,
    join_quals: &[String],
    anchor_quals: &[String],
    key_columns: &[String],
    matched: &mut Vec<String>,
) -> bool {
    match unwrap_expr(expr) {
        Expr::BinaryOp {
            left,
            op: BinaryOperator::And,
            right,
        } => {
            equalities(left, join_quals, anchor_quals, key_columns, matched)
                && equalities(right, join_quals, anchor_quals, key_columns, matched)
        }
        Expr::BinaryOp {
            op: BinaryOperator::Or,
            ..
        } => false,
        Expr::BinaryOp {
            left,
            op: BinaryOperator::Eq,
            right,
        } => {
            if let Some(column) = key_equality(left, right, join_quals, anchor_quals, key_columns) {
                matched.push(column);
            }
            true
        }
        _ => true,
    }
}

fn key_equality(
    left: &Expr,
    right: &Expr,
    join_quals: &[String],
    anchor_quals: &[String],
    key_columns: &[String],
) -> Option<String> {
    for (join_side, other) in [(left, right), (right, left)] {
        let Some(column) = qualified_column(join_side, join_quals) else {
            continue;
        };
        if key_columns
            .iter()
            .any(|key| key.eq_ignore_ascii_case(&column))
            && (qualified_column(other, anchor_quals).is_some() || literal(other))
        {
            return Some(column);
        }
    }
    None
}

fn literal(expr: &Expr) -> bool {
    match unwrap_expr(expr) {
        Expr::Value(value) => !matches!(value.value, Value::Null),
        _ => false,
    }
}
