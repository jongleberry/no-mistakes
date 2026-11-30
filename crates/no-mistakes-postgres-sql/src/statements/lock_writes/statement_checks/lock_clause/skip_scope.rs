use super::{from, ident_key, join_factors, skip_targets, Query, SetExpr, TableFactor};

pub(in super::super) fn skipped_subqueries(
    query: &Query,
    inherited_skip: bool,
) -> Vec<*const Query> {
    let targets = skip_targets(query);
    let mut selected: Vec<*const Query> = Vec::new();
    let all = inherited_skip || targets.contains(&None);
    if all {
        if let SetExpr::Query(inner) = query.body.as_ref() {
            selected.push(inner.as_ref());
        }
    }
    if inherited_skip || !targets.is_empty() {
        for table in from(query).iter().flat_map(join_factors) {
            select_skipped_subqueries(table, all, &targets, &mut selected);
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
