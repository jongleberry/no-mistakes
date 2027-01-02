mod constrain;
mod having;
pub(super) use having::scan_filters;
mod output_labels;
mod outputs;
mod projection;
pub(crate) use projection::Identity;
pub use projection::Projection;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod coverage_soundness_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod coverage_tests;
#[cfg(test)]
mod tests;
use super::SqlRelationPredicateFact;
use crate::idents::{ident_key, object_name_key};
use constrain::Instance;
use having::Filters;
use sqlparser::ast::{
    Expr, JoinConstraint, JoinOperator, ObjectName, ObjectNamePart, Select, Spanned, TableFactor,
    TableWithJoins,
};
pub(super) fn select_relations_projected(
    ranked: &[(&Select, &Expr)],
    select: &Select,
    ctes: &[String],
    positions: super::value::PlaceholderPositions<'_>,
    projection: &impl Projection,
) -> Vec<SqlRelationPredicateFact> {
    let mut facts = relations_for(
        scan_filters(select, positions),
        &select.from,
        constrain::Selection::new(select, ranked),
        ctes,
        positions,
        projection,
    );
    super::joined_nulls::attach(select, ctes, &mut facts);
    facts
}
pub(super) fn write_relations(
    _sql: &str,
    tables: &[TableWithJoins],
    selection: Option<&Expr>,
    ctes: &[String],
    positions: super::value::PlaceholderPositions<'_>,
) -> Vec<SqlRelationPredicateFact> {
    let having = Filters::default();
    relations_for(having, tables, selection.into(), ctes, positions, &Identity)
}
/// Base table name when `name` is not an in-scope CTE. Schema-qualified
/// references stay tables even if a CTE reuses the unqualified name.
pub(super) fn base_table(name: &ObjectName, ctes: &[String]) -> Option<String> {
    let idents = name
        .0
        .iter()
        .filter(|part| matches!(part, ObjectNamePart::Identifier(_)))
        .count();
    let table = crate::idents::object_name_key(name);
    if table.is_empty() {
        return None;
    }
    if idents <= 1 && ctes.contains(&table) {
        None
    } else {
        Some(table)
    }
}
fn relations_for(
    having: Filters<'_>,
    tables: &[TableWithJoins],
    selection: constrain::Selection<'_>,
    ctes: &[String],
    positions: super::value::PlaceholderPositions<'_>,
    projection: &impl Projection,
) -> Vec<SqlRelationPredicateFact> {
    let mut gathered = Gather {
        positions,
        ..Gather::default()
    };
    for table in tables {
        let start = gathered.instances.len();
        walk_relation(
            &table.relation,
            WalkScope::new(false, None),
            ctes,
            &mut gathered,
            projection,
        );
        for join in &table.joins {
            if join_changes_layout(&join.join_operator) {
                gathered.outputs.opaque();
            }
            let right = gathered.instances.len();
            let on = super::select::join_expr(&join.join_operator);
            if join_filters_left(&join.join_operator) {
                if let Some(on) = on {
                    for instance in &mut gathered.instances[start..right] {
                        gather::record_visible_on(instance, on);
                    }
                }
            }
            let constrained_right = join_filters_right(&join.join_operator);
            walk_relation(
                &join.relation,
                WalkScope::new(constrained_right, on),
                ctes,
                &mut gathered,
                projection,
            );
            gather::rows::record(
                &mut gathered.instances,
                start,
                right,
                &join.join_operator,
                projection,
            );
            let after_right = gathered.instances.len();
            gather::record_using_peers(
                &mut gathered.instances,
                start,
                after_right,
                &non_full_using_columns(&join.join_operator),
            );
        }
    }
    let index_filter = having
        .index_filter(selection.predicate, tables, positions)
        .map(std::sync::Arc::new);
    let constrained = constrain::constrain_projected(
        &gathered.instances,
        selection,
        gathered.from_items,
        gathered.all_base,
        &gathered.outputs,
        positions,
        projection,
    );
    gathered
        .instances
        .iter()
        .zip(constrained)
        .map(|(instance, projected)| SqlRelationPredicateFact {
            joined_guard: None,
            index_filter: index_filter.clone(),
            line: instance.line,
            table: instance.table.clone(),
            alias: instance.alias.clone(),
            column_aliases: instance.column_aliases.clone(),
            null_columns: projected.null_columns,
            constrained_columns: projected.constrained,
            unqualified_columns: projected.unqualified,
            pending_comparisons: projected.pending_comparisons,
            join_scoped_columns: projected.join_scoped_columns,
            null_join_columns: instance.null_join_columns.clone(),
            join_alias_columns: instance.outer_join_column_aliases.clone(),
            inner_scope_predicates: projected.inner_scope,
            uncertain_unqualified_columns: projected.uncertain_unqualified,
            write: None,
        })
        .collect()
}
pub(super) fn join_filters_left(op: &JoinOperator) -> bool {
    matches!(
        op,
        JoinOperator::Join(_)
            | JoinOperator::Inner(_)
            | JoinOperator::Right(_)
            | JoinOperator::RightOuter(_)
    )
}
pub(super) fn join_filters_right(op: &JoinOperator) -> bool {
    matches!(
        op,
        JoinOperator::Join(_)
            | JoinOperator::Inner(_)
            | JoinOperator::Left(_)
            | JoinOperator::LeftOuter(_)
    )
}
pub(super) fn non_full_using_columns(op: &JoinOperator) -> Vec<String> {
    let constraint = match op {
        JoinOperator::Join(c)
        | JoinOperator::Inner(c)
        | JoinOperator::Left(c)
        | JoinOperator::LeftOuter(c)
        | JoinOperator::Right(c)
        | JoinOperator::RightOuter(c) => c,
        _ => return Vec::new(),
    };
    let (JoinConstraint::Using(cols) | JoinConstraint::UsingAlias(cols, _)) = constraint else {
        return Vec::new();
    };
    cols.iter().map(object_name_key).collect()
}

mod gather;
use gather::{join_changes_layout, walk_relation, Gather, WalkScope};
