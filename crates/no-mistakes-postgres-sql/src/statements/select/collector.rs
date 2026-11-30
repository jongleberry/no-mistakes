use super::super::predicates::Projection;
use super::super::SqlSelectFact;
use super::projection::Policy;
use super::{from, nested, shapes, stars, uses};
use crate::star_projection::{keeps_narrowing, narrowed_ctes, query_order, WholeRowUses};
use sqlparser::ast::{OrderByExpr, Query, Select, SetExpr, Statement};

struct Collector<'sql, 'positions, 'out, P> {
    sql: &'sql str,
    policy: Policy<'positions, P>,
    out: &'out mut Vec<SqlSelectFact>,
    narrowed: bool,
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
        let narrowed_ctes = narrowed_ctes(query);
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
    let order = query_order(query);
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
            SetExpr::Query(query) => collect_query_projected(
                self.sql,
                query,
                ctes,
                in_insert_select,
                in_exists,
                self.policy.with_narrowed(self.narrowed),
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

    fn push_select(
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
        super::super::exists::collect_from_select_at(
            sql,
            select,
            policy.positions,
            &mut exists_set_operations,
        );
        if let Some(whole_rows) = WholeRowUses::for_derived(select, self.narrowed, order) {
            from::collect_derived_queries(
                sql,
                &select.from,
                ctes,
                in_insert_select,
                policy,
                Some(&whole_rows),
                out,
            );
        }
        nested::collect_at(sql, select, ctes, in_insert_select, policy, out);
        let relations = super::super::predicates::select_relations_projected(
            sql,
            select,
            ctes,
            policy.positions,
            policy.projection,
        );
        let shapes = shapes::collect(select);
        let line = super::line::select_line(select, &tables);
        let star_projections = if in_exists {
            Vec::new()
        } else {
            stars::collect(select, ctes, line, self.narrowed)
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
            catalog_predicates: super::catalog_predicates::collect(select, ctes),
        });
    }
}
