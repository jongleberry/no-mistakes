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
    is_cte: &dyn Fn(&ObjectName) -> bool,
) -> bool {
    let skipped = skip_targets(query);
    query.locks.iter().any(|lock| match lock.nonblock {
        Some(NonBlock::SkipLocked) => false,
        Some(NonBlock::Nowait) => true,
        None if inherited_skip || skipped.contains(&None) => false,
        None => {
            let target = lock.of.as_ref().and_then(object_name_ident).map(ident_key);
            from(query)
                .iter()
                .flat_map(join_factors)
                .any(|table| unskipped(table, &skipped, is_cte, target.as_deref()))
        }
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
    is_cte: &dyn Fn(&ObjectName) -> bool,
    target: Option<&str>,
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
            applies_to(range, skipped, target) && has_unskipped_source(subquery, is_cte)
        }
        TableFactor::NestedJoin {
            table_with_joins, ..
        } => join_factors(table_with_joins).any(|table| unskipped(table, skipped, is_cte, target)),
        _ => false,
    }
}

fn applies_to(range: Option<String>, skipped: &[Option<String>], target: Option<&str>) -> bool {
    target.is_none_or(|target| range.as_deref() == Some(target)) && !skipped.contains(&range)
}

fn has_unskipped_source(query: &Query, inherited_cte: &dyn Fn(&ObjectName) -> bool) -> bool {
    let skipped = skip_targets(query);
    let is_cte = |name: &ObjectName| {
        inherited_cte(name)
            || query.with.as_ref().is_some_and(|with| {
                with.cte_tables.iter().any(|cte| {
                    matches!(name.0.as_slice(), [sqlparser::ast::ObjectNamePart::Identifier(name)]
                    if ident_key(name) == ident_key(&cte.alias.name))
                })
            })
    };
    !skipped.contains(&None)
        && from(query)
            .iter()
            .flat_map(join_factors)
            .any(|table| unskipped(table, &skipped, &is_cte, None))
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
