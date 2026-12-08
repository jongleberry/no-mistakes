use super::qualified_column;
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

pub(super) fn preserves_rows(
    join: &Join,
    base_quals: &[String],
    catalog: &SchemaCatalog,
    reject_inheritance_parents: bool,
) -> bool {
    if join.global {
        return false;
    }
    let constraint = match &join.join_operator {
        JoinOperator::Left(constraint) | JoinOperator::LeftOuter(constraint) => constraint,
        _ => return false,
    };
    let JoinConstraint::On(expr) = constraint else {
        return false;
    };
    let Some((name, quals)) = plain_table(&join.relation) else {
        return false;
    };
    if catalog.view_relation(&name).is_some()
        || (reject_inheritance_parents && catalog.has_inheritance_descendants(&name))
    {
        return false;
    }
    let Some(primary_key) = catalog
        .bounded_relation(&name)
        .and_then(|table| table.primary_key.clone())
        .filter(|key| !key.is_empty())
    else {
        return false;
    };
    let mut matched = Vec::new();
    if !equalities(expr, &quals, base_quals, &primary_key, &mut matched) {
        return false;
    }
    primary_key
        .iter()
        .all(|column| matched.iter().any(|got| got.eq_ignore_ascii_case(column)))
}

fn equalities(
    expr: &Expr,
    join_quals: &[String],
    base_quals: &[String],
    primary_key: &[String],
    matched: &mut Vec<String>,
) -> bool {
    match unwrap_expr(expr) {
        Expr::BinaryOp {
            left,
            op: BinaryOperator::And,
            right,
        } => {
            equalities(left, join_quals, base_quals, primary_key, matched)
                && equalities(right, join_quals, base_quals, primary_key, matched)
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
            if let Some(column) = pk_equality(left, right, join_quals, base_quals, primary_key) {
                matched.push(column);
            }
            true
        }
        _ => true,
    }
}

fn pk_equality(
    left: &Expr,
    right: &Expr,
    join_quals: &[String],
    base_quals: &[String],
    primary_key: &[String],
) -> Option<String> {
    for (join_side, other) in [(left, right), (right, left)] {
        let Some(column) = qualified_column(join_side, join_quals) else {
            continue;
        };
        if primary_key
            .iter()
            .any(|key| key.eq_ignore_ascii_case(&column))
            && (qualified_column(other, base_quals).is_some() || literal(other))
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
