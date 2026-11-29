use crate::idents::{ident_key, object_name_identity, relation_part_key};
use sqlparser::ast::{LimitClause, LockType, NonBlock, Query, SetExpr, TableFactor};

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

pub(super) fn blocks_guard(query: &Query) -> bool {
    let skipped: Vec<_> = query
        .locks
        .iter()
        .filter(|lock| lock.nonblock == Some(NonBlock::SkipLocked))
        .map(|lock| lock.of.as_ref().map(object_name_identity))
        .collect();
    query.locks.iter().any(|lock| match lock.nonblock {
        Some(NonBlock::SkipLocked) => false,
        Some(NonBlock::Nowait) => true,
        None if skipped.contains(&None) => false,
        None if skipped.is_empty() => true,
        None => lock.of.as_ref().map_or_else(
            || has_unskipped_relation(query, &skipped),
            |target| !skipped.contains(&Some(object_name_identity(target))),
        ),
    })
}

fn has_unskipped_relation(query: &Query, skipped: &[Option<String>]) -> bool {
    let SetExpr::Select(select) = query.body.as_ref() else {
        return false;
    };
    select.from.iter().any(|from| {
        std::iter::once(&from.relation)
            .chain(from.joins.iter().map(|join| &join.relation))
            .any(|table| match table {
                TableFactor::Table { name, alias, .. } => {
                    let name = alias.as_ref().map_or_else(
                        || object_name_identity(name),
                        |alias| relation_part_key(&ident_key(&alias.name)),
                    );
                    !skipped.contains(&Some(name))
                }
                TableFactor::Derived {
                    subquery, alias, ..
                } => {
                    alias.as_ref().is_none_or(|alias| {
                        !skipped.contains(&Some(relation_part_key(&ident_key(&alias.name))))
                    }) && has_unskipped_relation(subquery, &[])
                }
                _ => false,
            })
    })
}
