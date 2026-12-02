use crate::idents::{ident_key, object_name_ident, unwrap_expr};
use sqlparser::ast::{
    Expr, LimitClause, LockType, NonBlock, ObjectName, Query, SetExpr, TableFactor, TableWithJoins,
    Value,
};

mod skip_scope;
pub(super) use skip_scope::skipped_subqueries;

pub(super) fn bounds_rows(query: &Query) -> bool {
    query.limit_clause.as_ref().is_some_and(|limit| {
        !matches!(limit, LimitClause::LimitOffset { limit: None, offset: None, limit_by } if limit_by.is_empty())
    })
}

pub(super) fn retains_first_row(limit: Option<&LimitClause>) -> bool {
    match limit {
        None => true,
        Some(LimitClause::LimitOffset {
            limit,
            offset: None,
            limit_by,
        }) if limit_by.is_empty() => limit.as_ref().is_none_or(|limit| {
            matches!(unwrap_expr(limit), Expr::Value(value) if match &value.value {
                Value::Null => true,
                Value::Number(number, _) => number.parse::<i64>().is_ok_and(|count| count > 0),
                _ => false,
            })
        }),
        _ => false,
    }
}

pub(super) fn replaceable(query: &Query, covers_update_lock: bool) -> bool {
    !query.locks.is_empty()
        && query.locks.iter().all(|lock| {
            lock.nonblock.is_none() && (covers_update_lock || lock.lock_type == LockType::Share)
        })
        && query.fetch.is_none()
        && query.limit_clause.as_ref().is_none_or(|limit| {
            matches!(limit, LimitClause::LimitOffset { offset: None, limit_by, .. } if limit_by.is_empty())
        })
}

pub(super) fn skip_targets(query: &Query) -> Vec<Option<String>> {
    query
        .locks
        .iter()
        .filter(|lock| lock.nonblock == Some(NonBlock::SkipLocked))
        .map(|lock| lock.of.as_ref().and_then(object_name_ident).map(ident_key))
        .collect()
}

pub(super) fn blocks_guard(
    query: &Query,
    inherited_skip: bool,
    skipped: &[Option<String>],
    is_cte: &dyn Fn(&ObjectName) -> bool,
) -> bool {
    query.locks.iter().any(|lock| match lock.nonblock {
        Some(NonBlock::SkipLocked) => false,
        None if inherited_skip || skipped.contains(&None) => false,
        policy => {
            let target = lock.of.as_ref().and_then(object_name_ident).map(ident_key);
            let (skipped, respect_wait_policy) = if policy == Some(NonBlock::Nowait) {
                (&[][..], false)
            } else {
                (skipped, true)
            };
            has_source(
                query,
                skipped,
                is_cte,
                target.as_deref(),
                respect_wait_policy,
            )
        }
    })
}

fn has_source(
    query: &Query,
    skipped: &[Option<String>],
    is_cte: &dyn Fn(&ObjectName) -> bool,
    target: Option<&str>,
    respect_wait_policy: bool,
) -> bool {
    if let SetExpr::Query(inner) = query.body.as_ref() {
        return has_unskipped_source(inner, is_cte, skipped, target, respect_wait_policy);
    }
    if let SetExpr::Table(table) = query.body.as_ref() {
        let Some(name) = &table.table_name else {
            return false;
        };
        let relation = ObjectName(
            table
                .schema_name
                .iter()
                .chain(std::iter::once(name))
                .cloned()
                .map(sqlparser::ast::ObjectNamePart::Identifier)
                .collect(),
        );
        return !is_cte(&relation) && applies_to(Some(ident_key(name)), skipped, target);
    }
    from(query)
        .iter()
        .flat_map(join_factors)
        .any(|table| unskipped(table, skipped, is_cte, target, respect_wait_policy))
}

fn from(query: &Query) -> &[TableWithJoins] {
    match query.body.as_ref() {
        SetExpr::Select(select) => &select.from,
        _ => &[],
    }
}

fn join_factors(join: &TableWithJoins) -> impl Iterator<Item = &TableFactor> {
    std::iter::once(&join.relation).chain(join.joins.iter().map(|join| &join.relation))
}

fn unskipped(
    table: &TableFactor,
    skipped: &[Option<String>],
    is_cte: &dyn Fn(&ObjectName) -> bool,
    target: Option<&str>,
    respect_wait_policy: bool,
) -> bool {
    match table {
        TableFactor::Table {
            name,
            alias,
            args: None,
            ..
        } => {
            let range = alias
                .as_ref()
                .map(|alias| &alias.name)
                .or_else(|| object_name_ident(name));
            !is_cte(name) && applies_to(range.map(ident_key), skipped, target)
        }
        TableFactor::Derived {
            subquery, alias, ..
        } => {
            let range = alias.as_ref().map(|alias| ident_key(&alias.name));
            applies_to(range, skipped, target)
                && has_unskipped_source(subquery, is_cte, &[], None, respect_wait_policy)
        }
        TableFactor::NestedJoin {
            table_with_joins,
            alias,
        } => {
            if alias.is_some() && target.is_some() {
                return false;
            }
            let skipped = if alias.is_some() { &[] } else { skipped };
            join_factors(table_with_joins)
                .any(|table| unskipped(table, skipped, is_cte, target, respect_wait_policy))
        }
        _ => false,
    }
}

fn applies_to(range: Option<String>, skipped: &[Option<String>], target: Option<&str>) -> bool {
    target.is_none_or(|target| range.as_deref() == Some(target)) && !skipped.contains(&range)
}

fn has_unskipped_source(
    query: &Query,
    inherited_cte: &dyn Fn(&ObjectName) -> bool,
    inherited_targets: &[Option<String>],
    target: Option<&str>,
    respect_wait_policy: bool,
) -> bool {
    let skipped = if respect_wait_policy {
        let mut targets = skip_targets(query);
        targets.extend_from_slice(inherited_targets);
        targets
    } else {
        Vec::new()
    };
    let is_cte = |name: &ObjectName| {
        inherited_cte(name)
            || query.with.as_ref().is_some_and(|with| {
                with.cte_tables.iter().any(|cte| {
                    matches!(name.0.as_slice(), [sqlparser::ast::ObjectNamePart::Identifier(name)]
                    if ident_key(name) == ident_key(&cte.alias.name))
                })
            })
    };
    !skipped.contains(&None) && has_source(query, &skipped, &is_cte, target, respect_wait_policy)
}
