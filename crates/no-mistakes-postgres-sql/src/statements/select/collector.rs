mod push;
use super::super::predicates::Projection;
use super::super::SqlSelectFact;
use super::projection::Policy;
use super::stars::StarScope;
use super::{nested, WalkScope};
use crate::star_projection::{cte_demands, query_order};
use sqlparser::ast::{OrderByExpr, Query};

pub(super) struct Collector<'sql, 'positions, 'out, P> {
    pub(super) sql: &'sql str,
    pub(super) policy: Policy<'positions, P>,
    pub(super) outer_scopes: &'sql [StarScope],
    pub(super) out: &'out mut Vec<SqlSelectFact>,
    pub(super) narrowed: bool,
}

pub(super) struct OrderedQuery<'a, 'positions, P: Projection> {
    pub(super) query: &'a Query,
    pub(super) scope: WalkScope<'a>,
    pub(super) in_exists: bool,
    pub(super) policy: Policy<'positions, P>,
    pub(super) outer_order: &'a [OrderByExpr],
}

pub fn collect_query_projected(
    sql: &str,
    query: &Query,
    outer_ctes: &[String],
    in_insert_select: bool,
    in_exists: bool,
    policy: Policy<'_, impl Projection>,
    out: &mut Vec<SqlSelectFact>,
) {
    let scope = WalkScope {
        sql,
        ctes: outer_ctes,
        in_insert_select,
        outer_scopes: &[],
    };
    collect_query_projected_with_outer(query, scope, in_exists, policy, out);
}

pub(in crate::statements) fn collect_query_projected_with_outer(
    query: &Query,
    scope: WalkScope<'_>,
    in_exists: bool,
    policy: Policy<'_, impl Projection>,
    out: &mut Vec<SqlSelectFact>,
) {
    collect_ordered(
        OrderedQuery {
            query,
            scope,
            in_exists,
            policy,
            outer_order: &[],
        },
        out,
    );
}

pub(super) fn collect_ordered<P: Projection>(
    input: OrderedQuery<'_, '_, P>,
    out: &mut Vec<SqlSelectFact>,
) {
    let OrderedQuery {
        query,
        scope,
        in_exists,
        policy,
        outer_order,
    } = input;
    policy.projection.inspect_query(query);
    let narrowed = policy.narrowed;
    let policy = policy.with_narrowed(false);
    let mut ctes = scope.ctes.to_vec();
    if let Some(with) = &query.with {
        if with.recursive {
            ctes.extend(
                with.cte_tables
                    .iter()
                    .map(|cte| crate::idents::ident_key(&cte.alias.name)),
            );
        }
        let (narrowed_ctes, conditional) = cte_demands(query, narrowed, outer_order);
        for cte in &with.cte_tables {
            let start = out.len();
            let name = crate::idents::ident_key(&cte.alias.name);
            collect_query_projected_with_outer(
                &cte.query,
                scope.with_ctes(&ctes),
                false,
                policy.with_narrowed(narrowed_ctes.contains(&name)),
                out,
            );
            if let Some(names) = conditional
                .get(&name)
                .filter(|_| cte.alias.columns.is_empty())
            {
                mark_conditional(&cte.query, &mut out[start..], names.clone());
            }
            if !with.recursive {
                ctes.push(name);
            }
        }
    }
    let body_scope = scope.with_ctes(&ctes);
    nested::collect_query_expressions_at(query, body_scope, policy, out);
    let merged: Vec<OrderByExpr> = query_order(query)
        .iter()
        .chain(outer_order)
        .cloned()
        .collect();
    let order = merged.as_slice();
    Collector {
        sql: scope.sql,
        policy,
        outer_scopes: scope.outer_scopes,
        out,
        narrowed,
    }
    .collect_set(&query.body, &ctes, scope.in_insert_select, in_exists, order);
}

/// Only an unrenamed, direct base projection proves which columns the consumer sees.
pub(super) fn mark_conditional(query: &Query, output: &mut [SqlSelectFact], names: Vec<String>) {
    use crate::statements::SqlStarTargetKind;
    use sqlparser::ast::{SelectItem, SetExpr, TableFactor};
    let SetExpr::Select(select) = query.body.as_ref() else {
        return;
    };
    let [table] = select.from.as_slice() else {
        return;
    };
    let TableFactor::Table {
        alias, args: None, ..
    } = &table.relation
    else {
        return;
    };
    let options = match select.projection.as_slice() {
        [SelectItem::Wildcard(options)]
        | [SelectItem::QualifiedWildcard(
            sqlparser::ast::SelectItemQualifiedWildcardKind::ObjectName(_),
            options,
        )] => options,
        _ => return,
    };
    if !table.joins.is_empty()
        || alias.as_ref().is_some_and(|a| !a.columns.is_empty())
        || *options != Default::default()
        || !crate::star_projection::narrows_projection(select, true)
    {
        return;
    }
    // A CTE-only SELECT can emit no fact, leaving a nested definition last.
    let start = select.select_token.0.span.start;
    let position = (start.line as usize, start.column as usize);
    if let Some(last) = output
        .last_mut()
        .filter(|fact| fact.sql_position == position && fact.tables.len() == 1)
    {
        if let [star] = last.star_projections.as_mut_slice() {
            if matches!(star.target_kind, SqlStarTargetKind::Relation) {
                star.target_kind = SqlStarTargetKind::RelationUnlessColumns(names);
            }
        }
    }
}
