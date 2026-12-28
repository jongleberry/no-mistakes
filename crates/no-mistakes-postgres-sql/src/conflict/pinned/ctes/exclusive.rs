//! A narrow UNION ALL proof: one branch reads a non-null value; the other
//! needs an UPDATE input inserted only when that same stored value is null.
use crate::conflict::single_row::{projection_expr, single_valued};
use crate::idents::{ident_key, object_name_identity, relation_part_key};
use sqlparser::ast::{
    Cte, CteAsMaterialized, Distinct, Expr, GroupByExpr, Query, Select, SetExpr, SetOperator,
    SetQuantifier, Statement, TableFactor, TableWithJoins, UpdateTableFromKind, With,
};

pub(super) fn branches(query: &Query, with: &With) -> Option<(String, String)> {
    let SetExpr::SetOperation {
        op: SetOperator::Union,
        set_quantifier: SetQuantifier::All,
        left,
        right,
    } = query.body.as_ref()
    else {
        return None;
    };
    let direct = plain_select(left)?;
    let changed = plain_select(right)?;
    let input = relation(&direct.from)?;
    let update = relation(&changed.from)?;
    let Expr::IsNotNull(value) = direct.selection.as_ref()? else {
        return None;
    };
    let Expr::Identifier(column) = value.as_ref() else {
        return None;
    };
    let cte = lookup(with, &input)?;
    if !matches!(cte.materialized, Some(CteAsMaterialized::Materialized)) {
        return None;
    }
    let exists = required_input(with, &update)?;
    let Expr::IsNull(value) = exists.selection.as_ref()? else {
        return None;
    };
    let Expr::Identifier(other) = value.as_ref() else {
        return None;
    };
    (relation(&exists.from)? == input && ident_key(column) == ident_key(other))
        .then_some((input, update))
}

fn required_input<'a>(with: &'a With, name: &str) -> Option<&'a Select> {
    let SetExpr::Update(Statement::Update(update)) = lookup(with, name)?.query.body.as_ref() else {
        return None;
    };
    let UpdateTableFromKind::AfterSet(tables) = update.from.as_ref()? else {
        return None;
    };
    let inserted = lookup(with, &relation(tables)?)?;
    let SetExpr::Insert(Statement::Insert(insert)) = inserted.query.body.as_ref() else {
        return None;
    };
    insert.returning.as_ref()?;
    let select = simple_query(insert.source.as_deref()?)?;
    if !select.from.is_empty() {
        return None;
    }
    let Expr::Exists {
        subquery,
        negated: false,
    } = select.selection.as_ref()?
    else {
        return None;
    };
    simple_query(subquery)
}

fn lookup<'a>(with: &'a With, name: &str) -> Option<&'a Cte> {
    with.cte_tables.iter().find(|cte| {
        cte.query.with.is_none() && relation_part_key(&ident_key(&cte.alias.name)) == name
    })
}

fn relation(tables: &[TableWithJoins]) -> Option<String> {
    let [table] = tables else { return None };
    let TableFactor::Table {
        name,
        args: None,
        alias: None,
        inheritance: None,
        ..
    } = &table.relation
    else {
        return None;
    };
    table.joins.is_empty().then(|| object_name_identity(name))
}

// An aggregate (even in ORDER BY) could emit a row when the guard fails.
fn simple_query(query: &Query) -> Option<&Select> {
    if query.with.is_some() || query.order_by.is_some() {
        return None;
    }
    plain_select(&query.body)
}

fn plain_select(body: &SetExpr) -> Option<&Select> {
    let SetExpr::Select(select) = body else {
        return None;
    };
    let simple = matches!(&select.group_by, GroupByExpr::Expressions(keys, _) if keys.is_empty())
        && select.having.is_none()
        // PostgreSQL evaluates DISTINCT ON keys even when they are not projected.
        && !matches!(&select.distinct, Some(Distinct::On(keys))
            if keys.iter().any(|key| !single_valued(key, true, &[])))
        && select
            .projection
            .iter()
            .all(|item| projection_expr(item).is_some_and(|expr| single_valued(expr, true, &[])));
    simple.then_some(select)
}
