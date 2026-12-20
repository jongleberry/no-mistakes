use super::{
    analyze::{finding, Finding},
    expressions::{column, ident, projection},
};
use no_mistakes_postgres_sql::star_projection::{
    classify_qualified_wildcard, QualifiedWildcardTarget,
};
use sqlparser::ast::{
    Distinct, Expr, GroupByExpr, Query, Select, SelectItem, SetExpr, SetOperator, SetQuantifier,
    TableFactor, WildcardAdditionalOptions,
};
use std::collections::BTreeMap;
pub(super) type Columns = Vec<String>;
fn output(body: &SetExpr) -> Option<Columns> {
    match body {
        SetExpr::Select(select) => select
            .projection
            .iter()
            .map(|item| match item {
                SelectItem::UnnamedExpr(expr) => column(expr).map(|(_, name)| name),
                SelectItem::ExprWithAlias { alias, .. } => Some(ident(alias)),
                _ => None,
            })
            .collect(),
        SetExpr::SetOperation { left, .. } => output(left),
        SetExpr::Query(query) => output(&query.body),
        _ => None,
    }
}
pub(super) fn columns(query: &Query) -> Option<Columns> {
    if query.with.as_ref().is_some_and(|with| with.recursive) {
        return None;
    }
    match query.body.as_ref() {
        SetExpr::SetOperation {
            op: SetOperator::Union,
            set_quantifier: SetQuantifier::None | SetQuantifier::Distinct,
            ..
        } => Some(output(&query.body).unwrap_or_default()),
        SetExpr::Query(query) => columns(query),
        _ => None,
    }
}
// UNION only proves uniqueness before the outer SELECT. Without function
// metadata even a nested call can return a set, and grouping sets can repeat.
fn preserves_rows(select: &Select) -> bool {
    use no_mistakes_postgres_sql::erased_visit_fn::visit_expressions;
    use std::ops::ControlFlow;

    matches!(&select.group_by, GroupByExpr::Expressions(keys, modifiers)
        if modifiers.is_empty() && keys.iter().all(|key| column(key).is_some()))
        && visit_expressions(&select.projection, |expr| {
            if matches!(expr, Expr::Function(_)) {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        })
        .is_continue()
}

pub(super) fn outer(
    select: &Select,
    ctes: &BTreeMap<String, Columns>,
    scope: &super::scope::CatalogScope<'_>,
) -> bool {
    if select.distinct != Some(Distinct::Distinct) {
        return false;
    }
    let [from] = select.from.as_slice() else {
        return false;
    };
    if !from.joins.is_empty() {
        return false;
    }
    let (columns, alias) = match &from.relation {
        TableFactor::Derived {
            subquery, alias, ..
        } if alias.as_ref().is_none_or(|a| a.columns.is_empty()) => {
            if !super::evidence::catalogued(subquery, scope) {
                return false;
            }
            let Some(columns) = columns(subquery) else {
                return false;
            };
            (columns, alias.as_ref().map(|a| ident(&a.name)))
        }
        TableFactor::Table {
            name,
            alias,
            args: None,
            ..
        } if alias.as_ref().is_none_or(|a| a.columns.is_empty()) => {
            if name.0.len() != 1 {
                return false;
            }
            let key = no_mistakes_postgres_sql::idents::object_name_key(name);
            let Some(columns) = ctes.get(&key) else {
                return false;
            };
            (
                columns.clone(),
                Some(alias.as_ref().map(|a| ident(&a.name)).unwrap_or(key)),
            )
        }
        _ => return false,
    };
    if !preserves_rows(select) {
        return false;
    }
    if select.projection.iter().any(|item| match item {
        SelectItem::Wildcard(options) => *options == WildcardAdditionalOptions::default(),
        SelectItem::QualifiedWildcard(kind, options) => {
            *options == WildcardAdditionalOptions::default()
                && alias
                    .as_ref()
                    .is_some_and(|alias| match classify_qualified_wildcard(kind) {
                        QualifiedWildcardTarget::ObjectName(name) => {
                            no_mistakes_postgres_sql::idents::object_name_key(name) == *alias
                        }
                        QualifiedWildcardTarget::ParenthesizedIdent(name) => {
                            // A same-named composite column expands only part of the UNION row.
                            ident(name) == *alias && !columns.is_empty() && !columns.contains(alias)
                        }
                        _ => false,
                    })
        }
        _ => false,
    }) {
        return true;
    }
    let Some(projection) = projection(select) else {
        return false;
    };
    let projected = projection
        .iter()
        .filter_map(|expr| column(expr))
        .collect::<Vec<_>>();
    !columns.is_empty()
        && columns.iter().all(|name| {
            projected
                .iter()
                .any(|(owner, col)| col == name && (owner.is_none() || owner == &alias))
        })
}

pub(super) fn arms(body: &SetExpr, scope: &super::scope::CatalogScope<'_>, out: &mut Vec<Finding>) {
    match body {
        SetExpr::SetOperation {
            op: SetOperator::Union,
            set_quantifier: SetQuantifier::None | SetQuantifier::Distinct,
            left,
            right,
        } => {
            arm(left, scope, out);
            arm(right, scope, out);
        }
        SetExpr::Query(query) if query.limit_clause.is_none() && query.fetch.is_none() => {
            scope.in_query(query, |scope| arms(&query.body, scope, out));
        }
        _ => {}
    }
}
fn arm(body: &SetExpr, scope: &super::scope::CatalogScope<'_>, out: &mut Vec<Finding>) {
    match body {
        SetExpr::Select(select)
            if select.distinct == Some(Distinct::Distinct)
                && super::evidence::catalogued(select, scope) =>
        {
            out.push(finding(
                select,
                "distinct-over-union",
                "UNION removes duplicate arm rows; remove the redundant arm DISTINCT",
            ));
        }
        SetExpr::Query(query) if query.limit_clause.is_none() && query.fetch.is_none() => {
            scope.in_query(query, |scope| arm(&query.body, scope, out));
        }
        _ => arms(body, scope, out),
    }
}
