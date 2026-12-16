use super::gather::{walk_relation, Gather, WalkScope};
use super::{join_filters_right, non_full_using_columns};
use crate::idents::ident_key;
use crate::statements::select;
use sqlparser::ast::{JoinConstraint, JoinOperator, TableAlias, TableWithJoins};

pub(in crate::statements::predicates) fn join_changes_layout(op: &JoinOperator) -> bool {
    let (JoinOperator::Join(c)
    | JoinOperator::Inner(c)
    | JoinOperator::Left(c)
    | JoinOperator::LeftOuter(c)
    | JoinOperator::Right(c)
    | JoinOperator::RightOuter(c)
    | JoinOperator::FullOuter(c)
    | JoinOperator::CrossJoin(c)) = op
    else {
        return false;
    };
    matches!(
        c,
        JoinConstraint::Natural | JoinConstraint::Using(_) | JoinConstraint::UsingAlias(_, _)
    )
}

pub(in super::super) fn record_using_peers(
    instances: &mut [super::constrain::Instance<'_>],
    start: usize,
    end: usize,
    columns: &[String],
) {
    if columns.is_empty() || end <= start {
        return;
    }
    let peers: std::collections::BTreeSet<usize> = (start..end).collect();
    for instance in &mut instances[start..end] {
        for column in columns {
            instance
                .using_merged_peers
                .entry(column.clone())
                .or_default()
                .extend(peers.iter().copied());
        }
    }
}

pub(super) fn walk_nested<'a>(
    table_with_joins: &'a TableWithJoins,
    alias: Option<&'a TableAlias>,
    scope: WalkScope<'a>,
    ctes: &[String],
    gathered: &mut Gather<'a>,
    projection: &impl super::Projection,
) {
    let start = gathered.instances.len();
    let output_start = gathered.outputs.item_count();
    let saved_all_base = gathered.all_base;
    let saved_nested_col_aliases = std::mem::take(&mut gathered.nested_col_aliases);
    let saved_nested_using = std::mem::replace(&mut gathered.nested_using_layout, false);
    if alias.is_some() {
        gathered.all_base = true;
    }
    let alias_cols: Vec<String> = alias
        .into_iter()
        .flat_map(|a| a.columns.iter().map(|c| ident_key(&c.name)))
        .collect();
    let own_has_col_aliases = !alias_cols.is_empty();

    let next_join_alias = scope.join_alias.or_else(|| alias.as_ref().map(|a| &a.name));
    let next_has_col_aliases = scope.join_has_column_aliases || own_has_col_aliases;
    walk_relation(
        &table_with_joins.relation,
        WalkScope {
            joined: if alias.is_some() { false } else { scope.joined },
            on: if alias.is_some() { None } else { scope.on },
            join_alias: next_join_alias,
            join_has_column_aliases: next_has_col_aliases,
        },
        ctes,
        gathered,
        projection,
    );
    let mut inner_col_aliases = std::mem::take(&mut gathered.nested_col_aliases);
    let mut inner_using_layout = std::mem::replace(&mut gathered.nested_using_layout, false);
    for join in &table_with_joins.joins {
        if join_changes_layout(&join.join_operator) {
            inner_using_layout = true;
            gathered.outputs.opaque();
        }
        let right = gathered.instances.len();
        walk_relation(
            &join.relation,
            WalkScope {
                joined: join_filters_right(&join.join_operator),
                on: select::join_expr(&join.join_operator),
                join_alias: next_join_alias,
                join_has_column_aliases: next_has_col_aliases,
            },
            ctes,
            gathered,
            projection,
        );
        super::record_nested_on(&mut gathered.instances, start, right, &join.join_operator);
        inner_col_aliases.extend(std::mem::take(&mut gathered.nested_col_aliases));
        inner_using_layout |= std::mem::replace(&mut gathered.nested_using_layout, false);
        let after_right = gathered.instances.len();
        record_using_peers(
            &mut gathered.instances,
            start,
            after_right,
            &non_full_using_columns(&join.join_operator),
        );
    }
    gathered.nested_col_aliases = saved_nested_col_aliases;
    if alias_cols.is_empty() {
        gathered
            .nested_col_aliases
            .extend(inner_col_aliases.iter().cloned());
    } else {
        gathered
            .nested_col_aliases
            .extend(alias_cols.iter().cloned());
    }
    gathered.nested_using_layout = saved_nested_using || inner_using_layout;
    if let Some(own_alias) = alias {
        let end = gathered.instances.len();
        for instance in &mut gathered.instances[start..end] {
            instance.outer_alias_hidden = true;
        }
        gathered.outputs.truncate(output_start);
        gathered.outputs.opaque();
        let group_all_base = gathered.all_base;
        gathered.all_base = saved_all_base && group_all_base;
        let members: Vec<usize> = (start..end).collect();
        let own_name = ident_key(&own_alias.name);
        if scope.joined {
            if let Some(expr) = scope.on {
                for instance in &mut gathered.instances[start..end] {
                    instance.extra_on.push(super::constrain::ExtraOn {
                        expr,
                        alias_hidden: true,
                        join_alias: Some(own_name.clone()),
                        join_members: members.clone(),
                        join_all_base: group_all_base,
                        join_has_column_aliases: own_has_col_aliases
                            || !inner_col_aliases.is_empty(),
                    });
                }
            }
        }
        if own_has_col_aliases {
            record_null_layout(
                &mut gathered.instances[start..end],
                &members,
                &alias_cols,
                group_all_base && inner_col_aliases.is_empty() && !inner_using_layout,
            );
        }
        if scope.join_alias.is_none() {
            for instance in &mut gathered.instances[start..end] {
                for extra in &mut instance.extra_on {
                    if extra.join_members.is_empty()
                        && extra.join_alias == instance.outer_join_alias
                    {
                        extra.join_members = members.clone();
                        extra.join_all_base = group_all_base;
                    }
                }
                // General column checks abstain on nested positional layouts.
                instance.outer_join_column_aliases = if own_has_col_aliases {
                    instance.null_join_columns.clone()
                } else if !inner_col_aliases.is_empty() {
                    Some((Vec::new(), inner_col_aliases.clone()))
                } else {
                    None
                };
                instance.outer_join_members = members.clone();
                instance.outer_join_all_base = group_all_base;
                instance.outer_join_has_column_aliases =
                    own_has_col_aliases || !inner_col_aliases.is_empty();
            }
        }
    }
}

// A parent without its own column list exposes each child's layout unchanged.
// Offsets are relative to the join that introduced the names.
fn record_null_layout(
    instances: &mut [super::constrain::Instance<'_>],
    members: &[usize],
    aliases: &[String],
    direct: bool,
) {
    let plain = instances
        .iter()
        .all(|i| i.using_merged_peers.is_empty() && i.column_aliases.is_empty());
    let layout = if direct && plain { members } else { &[] };
    for instance in instances {
        instance.null_join_columns = Some((layout.to_vec(), aliases.to_vec()));
    }
}
