use super::{from, ident_key, join_factors, object_name_ident, Query, SetExpr, TableFactor};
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
        for table in from(query).iter().flat_map(join_factors) {
            select_skipped_subqueries(table, all, &mut remaining, &mut selected);
        }
    }
    selected
}

fn select_skipped_subqueries(
    table: &TableFactor,
    all: bool,
    remaining: &mut BTreeSet<&str>,
    out: &mut Vec<*const Query>,
) {
    match table {
        TableFactor::Derived {
            subquery, alias, ..
        } => {
            if all
                || alias
                    .as_ref()
                    .is_some_and(|alias| remaining.remove(ident_key(&alias.name).as_str()))
            {
                out.push(subquery.as_ref());
            }
        }
        TableFactor::NestedJoin {
            table_with_joins,
            alias,
        } if all || alias.is_none() => {
            for table in join_factors(table_with_joins) {
                select_skipped_subqueries(table, all, remaining, out);
            }
        }
        TableFactor::Table { name, alias, .. } => {
            if let Some(name) = alias
                .as_ref()
                .map(|alias| &alias.name)
                .or_else(|| object_name_ident(name))
            {
                remaining.remove(ident_key(name).as_str());
            }
        }
        _ => {}
    }
}
