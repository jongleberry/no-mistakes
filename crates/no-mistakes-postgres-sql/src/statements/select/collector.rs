mod push;
use super::super::predicates::Projection;
use super::super::SqlSelectFact;
use super::nested;
use super::projection::Policy;
use crate::star_projection::{keeps_narrowing, narrowed_ctes, query_order};
use sqlparser::ast::{OrderByExpr, Query, SetExpr, Statement};

pub(super) struct Collector<'sql, 'positions, 'out, P> {
    sql: &'sql str,
    policy: Policy<'positions, P>,
    out: &'out mut Vec<SqlSelectFact>,
    narrowed: bool,
}

struct OrderedQuery<'a, 'positions, P: Projection> {
    sql: &'a str,
    query: &'a Query,
    outer_ctes: &'a [String],
    in_insert_select: bool,
    in_exists: bool,
    policy: Policy<'positions, P>,
    outer_order: &'a [OrderByExpr],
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
    collect_ordered(
        OrderedQuery {
            sql,
            query,
            outer_ctes,
            in_insert_select,
            in_exists,
            policy,
            outer_order: &[],
        },
        out,
    );
}

fn collect_ordered<P: Projection>(input: OrderedQuery<'_, '_, P>, out: &mut Vec<SqlSelectFact>) {
    let OrderedQuery {
        sql,
        query,
        outer_ctes,
        in_insert_select,
        in_exists,
        policy,
        outer_order,
    } = input;
    policy.projection.inspect_query(query);
    let narrowed = policy.narrowed;
    let policy = policy.with_narrowed(false);
    let mut ctes = outer_ctes.to_vec();
    if let Some(with) = &query.with {
        if with.recursive {
            ctes.extend(
                with.cte_tables
                    .iter()
                    .map(|cte| crate::idents::ident_key(&cte.alias.name)),
            );
        }
        let narrowed_ctes = narrowed_ctes(query, narrowed, outer_order);
        for cte in &with.cte_tables {
            let name = crate::idents::ident_key(&cte.alias.name);
            collect_query_projected(
                sql,
                &cte.query,
                &ctes,
                in_insert_select,
                false,
                policy.with_narrowed(narrowed_ctes.contains(&name)),
                out,
            );
            if !with.recursive {
                ctes.push(name);
            }
        }
    }
    nested::collect_query_expressions_at(sql, query, &ctes, in_insert_select, policy, out);
    let merged: Vec<OrderByExpr> = query_order(query)
        .iter()
        .chain(outer_order)
        .cloned()
        .collect();
    let order = merged.as_slice();
    Collector {
        sql,
        policy,
        out,
        narrowed,
    }
    .collect_set(&query.body, &ctes, in_insert_select, in_exists, order);
}

impl<P: Projection> Collector<'_, '_, '_, P> {
    fn collect_set(
        &mut self,
        expr: &SetExpr,
        ctes: &[String],
        in_insert_select: bool,
        in_exists: bool,
        order: &[OrderByExpr],
    ) {
        match expr {
            SetExpr::Select(select) => {
                self.push_select(select, ctes, in_insert_select, in_exists, order)
            }
            SetExpr::Query(query) => collect_ordered(
                OrderedQuery {
                    sql: self.sql,
                    query,
                    outer_ctes: ctes,
                    in_insert_select,
                    in_exists,
                    policy: self.policy.with_narrowed(self.narrowed),
                    outer_order: order,
                },
                self.out,
            ),
            SetExpr::SetOperation {
                op,
                set_quantifier,
                left,
                right,
            } => {
                let narrowed = self.narrowed;
                self.narrowed = narrowed && keeps_narrowing(op, set_quantifier);
                self.collect_set(left, ctes, in_insert_select, in_exists, &[]);
                self.collect_set(right, ctes, in_insert_select, in_exists, &[]);
                self.narrowed = narrowed;
            }
            SetExpr::Table(_) => self.policy.projection.table_arm(),
            SetExpr::Values(values) => {
                for expr in values.rows.iter().flat_map(|row| row.iter()) {
                    nested::walk_expr_projected(
                        self.sql,
                        expr,
                        ctes,
                        in_insert_select,
                        self.policy,
                        self.out,
                    );
                }
            }
            SetExpr::Insert(Statement::Insert(insert)) => {
                if let Some(source) = insert.source.as_deref() {
                    collect_query_projected(
                        self.sql,
                        source,
                        ctes,
                        true,
                        false,
                        self.policy,
                        self.out,
                    );
                }
            }
            _ => {}
        }
    }
}
