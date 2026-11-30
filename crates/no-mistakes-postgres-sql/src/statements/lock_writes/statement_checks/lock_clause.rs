use crate::idents::{ident_key, object_name_ident};
use sqlparser::ast::{
    LimitClause, LockType, NonBlock, ObjectName, Query, SetExpr, TableFactor, TableWithJoins,
};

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

fn skip_targets(query: &Query) -> Vec<Option<String>> {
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
    is_cte: &impl Fn(&ObjectName) -> bool,
) -> bool {
    let skipped = skip_targets(query);
    query.locks.iter().any(|lock| match lock.nonblock {
        Some(NonBlock::SkipLocked) => false,
        Some(NonBlock::Nowait) => true,
        None if inherited_skip || skipped.contains(&None) => false,
        None if skipped.is_empty() => true,
        None => lock.of.as_ref().map_or_else(
            || {
                from(query)
                    .iter()
                    .any(|join| join_factors(join).any(|table| unskipped(table, &skipped, is_cte)))
            },
            |target| !skipped.contains(&object_name_ident(target).map(ident_key)),
        ),
    })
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
    is_cte: &impl Fn(&ObjectName) -> bool,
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
            !is_cte(name) && !skipped.contains(&range.map(ident_key))
        }
        TableFactor::Derived {
            subquery, alias, ..
        } => {
            alias
                .as_ref()
                .is_none_or(|alias| !skipped.contains(&Some(ident_key(&alias.name))))
                && from(subquery)
                    .iter()
                    .any(|join| join_factors(join).any(|table| unskipped(table, &[], is_cte)))
        }
        TableFactor::NestedJoin {
            table_with_joins, ..
        } => join_factors(table_with_joins).any(|table| unskipped(table, skipped, is_cte)),
        _ => false,
    }
}

pub(super) fn skipped_subqueries(query: &Query, inherited_skip: bool) -> Vec<*const Query> {
    let targets = skip_targets(query);
    let mut selected = Vec::new();
    if inherited_skip || !targets.is_empty() {
        for table in from(query).iter().flat_map(join_factors) {
            select_skipped_subqueries(
                table,
                inherited_skip || targets.contains(&None),
                &targets,
                &mut selected,
            );
        }
    }
    selected
}

fn select_skipped_subqueries(
    table: &TableFactor,
    all: bool,
    targets: &[Option<String>],
    out: &mut Vec<*const Query>,
) {
    match table {
        TableFactor::Derived {
            subquery, alias, ..
        } => {
            if all
                || alias
                    .as_ref()
                    .is_some_and(|alias| targets.contains(&Some(ident_key(&alias.name))))
            {
                out.push(subquery.as_ref());
            }
        }
        TableFactor::NestedJoin {
            table_with_joins, ..
        } => {
            for table in join_factors(table_with_joins) {
                select_skipped_subqueries(table, all, targets, out);
            }
        }
        _ => {}
    }
}
