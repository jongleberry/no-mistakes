use super::{from, ident_key, object_name_ident, Query, SetExpr, TableFactor, TableWithJoins};
use std::collections::BTreeSet;

pub(in super::super) fn skipped_subqueries(
    query: &Query,
    inherited_skip: bool,
    targets: &[Option<String>],
) -> Vec<*const Query> {
    let mut selected: Vec<*const Query> = Vec::new();
    let all = inherited_skip || targets.contains(&None);
    if all {
        if let SetExpr::Query(inner) = query.body.as_ref() {
            selected.push(inner.as_ref());
        }
    }
    if inherited_skip || !targets.is_empty() {
        let mut remaining: BTreeSet<_> = targets.iter().flatten().map(String::as_str).collect();
        for table in from(query).iter().flat_map(join_ranges) {
            let applies =
                all || range_name(table).is_some_and(|name| remaining.remove(name.as_str()));
            if applies {
                if let TableFactor::Derived { subquery, .. } = table {
                    selected.push(subquery.as_ref());
                }
            }
        }
    }
    selected
}

pub(super) fn join_ranges(join: &TableWithJoins) -> Vec<&TableFactor> {
    let mut ranges = Vec::new();
    append_ranges(join, &mut ranges);
    ranges
}

fn append_ranges<'a>(join: &'a TableWithJoins, ranges: &mut Vec<&'a TableFactor>) {
    let factors =
        std::iter::once(&join.relation).chain(join.joins.iter().map(|join| &join.relation));
    for table in factors {
        if let TableFactor::NestedJoin {
            table_with_joins, ..
        } = table
        {
            append_ranges(table_with_joins, ranges);
        } else {
            ranges.push(table);
        }
    }
}

pub(super) fn range_name(table: &TableFactor) -> Option<String> {
    match table {
        TableFactor::Table { name, alias, .. } => alias
            .as_ref()
            .map(|alias| &alias.name)
            .or_else(|| object_name_ident(name))
            .map(ident_key),
        TableFactor::Derived { alias, .. } => alias.as_ref().map(|alias| ident_key(&alias.name)),
        _ => None,
    }
}
