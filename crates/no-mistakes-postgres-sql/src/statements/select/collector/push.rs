mod ranked;
use super::super::super::predicates::Projection;
use super::super::super::SqlSelectFact;
use super::super::{from, nested, shapes, stars, uses, WalkScope};
use super::{collect_ordered, collect_query_projected_with_outer, Collector, OrderedQuery};
use crate::star_projection::{keeps_narrowing, WholeRowUses};
use sqlparser::ast::{OrderByExpr, Select, SetExpr, Statement};

impl<P: Projection> Collector<'_, '_, '_, P> {
    pub(super) fn collect_set(
        &mut self,
        expr: &SetExpr,
        ctes: &[String],
        in_insert_select: bool,
        in_exists: bool,
        order: &[OrderByExpr],
    ) {
        let scope = WalkScope {
            sql: self.sql,
            ctes,
            in_insert_select,
            outer_scopes: self.outer_scopes,
        };
        match expr {
            SetExpr::Select(select) => {
                self.push_select(select, ctes, in_insert_select, in_exists, order);
            }
            SetExpr::Query(query) => collect_ordered(
                OrderedQuery {
                    query,
                    scope,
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
                    nested::walk_expr_projected(expr, scope, self.policy, self.out);
                }
            }
            SetExpr::Insert(Statement::Insert(insert)) => {
                if let Some(source) = insert.source.as_deref() {
                    let insert_scope = WalkScope {
                        sql: self.sql,
                        ctes,
                        in_insert_select: true,
                        outer_scopes: &[],
                    };
                    collect_query_projected_with_outer(
                        source,
                        insert_scope,
                        false,
                        self.policy,
                        self.out,
                    );
                }
            }
            _ => {}
        }
    }

    pub(super) fn push_select(
        &mut self,
        select: &Select,
        ctes: &[String],
        in_insert_select: bool,
        in_exists: bool,
        order: &[OrderByExpr],
    ) {
        let sql = self.sql;
        let policy = self.policy;
        let out = &mut self.out;
        let tables = from::table_names(&select.from, ctes);
        let mut exists_set_operations = Vec::new();
        super::super::super::exists::collect_from_select_at(
            sql,
            select,
            policy.positions,
            &mut exists_set_operations,
        );
        let scope = WalkScope {
            sql,
            ctes,
            in_insert_select,
            outer_scopes: self.outer_scopes,
        };
        let ranked = ranked::proofs(select);
        let child_policy = super::super::projection::Policy {
            ranked: &ranked,
            ..policy
        };
        let local_scope = stars::StarScope::from_from(&select.from, ctes);
        if let Some(whole_rows) = WholeRowUses::for_derived(select, self.narrowed, order) {
            from::collect_derived_queries(
                &select.from,
                scope,
                child_policy,
                Some(&whole_rows),
                out,
            );
        }
        let child_outer = stars::StarScope::with_outer(local_scope.clone(), self.outer_scopes);
        let nested_start = out.len();
        nested::collect_at(select, scope, &child_outer, child_policy, out);
        let mut relations = super::super::super::predicates::select_relations_projected(
            policy.ranked,
            select,
            ctes,
            policy.positions,
            policy.projection,
        );
        crate::statements::joined_nulls::attach(
            select,
            ctes,
            &mut relations,
            &mut out[nested_start..],
        );
        let shapes = shapes::collect(select);
        let line = super::super::line::select_line(select, &tables);
        let star_projections = if in_exists {
            Vec::new()
        } else {
            stars::collect_with_scope(select, &local_scope, self.outer_scopes, line, self.narrowed)
        };
        let column_uses = uses::collect(select, order, ctes, line, policy.positions);
        if tables.is_empty()
            && exists_set_operations.is_empty()
            && relations.is_empty()
            && shapes.not_in_subqueries.is_empty()
            && shapes.count_existence_checks.is_empty()
            && star_projections.is_empty()
            && column_uses.is_empty()
        {
            return;
        }
        out.push(SqlSelectFact {
            sql_position: (
                select.select_token.0.span.start.line as usize,
                select.select_token.0.span.start.column as usize,
            ),
            line,
            tables,
            predicate_sql: from::predicate_text(select),
            exists_set_operations,
            relations,
            in_insert_select,
            not_in_subqueries: shapes.not_in_subqueries,
            not_in_columns: shapes.not_in_columns,
            count_existence_checks: shapes.count_existence_checks,
            star_projections,
            column_uses,
            catalog_predicates: super::super::catalog_predicates::collect(select, ctes),
        });
    }
}
