mod joins;

use super::super::predicates::Projection;
use super::super::SqlSelectFact;
use super::projection::Policy;
use super::stars::StarScope;
use super::WalkScope;
use crate::erased_visit::VisitErased;
use sqlparser::ast::{
    Expr, GroupByExpr, Query, Select, SelectItem, SelectItemQualifiedWildcardKind, SetExpr,
};

pub(super) fn collect_at(
    select: &Select,
    scope: WalkScope<'_>,
    child_outer: &[StarScope],
    policy: Policy<'_, impl Projection>,
    out: &mut Vec<SqlSelectFact>,
) {
    let child_scope = scope.with_outer(child_outer);
    for expr in select.selection.iter().chain(select.having.iter()) {
        walk_expr_projected(expr, child_scope, policy, out);
    }
    for item in &select.projection {
        match item {
            SelectItem::UnnamedExpr(expr)
            | SelectItem::ExprWithAlias { expr, .. }
            | SelectItem::ExprWithAliases { expr, .. }
            | SelectItem::QualifiedWildcard(SelectItemQualifiedWildcardKind::Expr(expr), _) => {
                walk_expr_projected(expr, child_scope, policy, out);
            }
            _ => {}
        }
    }
    if let GroupByExpr::Expressions(exprs, _) = &select.group_by {
        for expr in exprs {
            walk_expr_projected(expr, child_scope, policy, out);
        }
    }
    joins::walk_from_joins(&select.from, scope, policy, out);
}

pub(in crate::statements) fn walk_expr_projected(
    expr: &Expr,
    scope: WalkScope<'_>,
    policy: Policy<'_, impl Projection>,
    out: &mut Vec<SqlSelectFact>,
) {
    walk_node_projected(expr, scope, policy, out);
}

pub(in crate::statements) fn walk_node_projected<T: sqlparser::ast::Visit>(
    node: &T,
    scope: WalkScope<'_>,
    policy: Policy<'_, impl Projection>,
    out: &mut Vec<SqlSelectFact>,
) {
    let _ = node.visit_erased(&mut Queries {
        scope,
        out,
        depth: 0,
        in_exists: false,
        policy,
    });
}

struct Queries<'a, P> {
    scope: WalkScope<'a>,
    out: &'a mut Vec<SqlSelectFact>,
    depth: usize,
    in_exists: bool,
    policy: Policy<'a, P>,
}

impl<P: Projection> sqlparser::ast::Visitor for Queries<'_, P> {
    type Break = ();
    fn pre_visit_expr(&mut self, expr: &Expr) -> std::ops::ControlFlow<()> {
        if self.depth == 0 {
            self.in_exists = matches!(expr, Expr::Exists { .. });
        }
        std::ops::ControlFlow::Continue(())
    }
    fn pre_visit_query(&mut self, query: &Query) -> std::ops::ControlFlow<()> {
        if self.depth == 0 {
            super::collector::collect_query_projected_with_outer(
                query,
                self.scope,
                self.in_exists,
                self.policy,
                self.out,
            );
        }
        self.depth += 1;
        std::ops::ControlFlow::Continue(())
    }
    fn post_visit_query(&mut self, _: &Query) -> std::ops::ControlFlow<()> {
        self.depth -= 1;
        std::ops::ControlFlow::Continue(())
    }
}

pub(super) fn collect_query_expressions_at(
    query: &Query,
    scope: WalkScope<'_>,
    policy: Policy<'_, impl Projection>,
    out: &mut Vec<SqlSelectFact>,
) {
    if let Some(order_by) = &query.order_by {
        let mut body = query.body.as_ref();
        let mut ctes = scope.ctes.to_vec();
        while let SetExpr::Query(inner) = body {
            if let Some(with) = &inner.with {
                ctes.extend(
                    with.cte_tables
                        .iter()
                        .map(|cte| crate::idents::ident_key(&cte.alias.name)),
                );
            }
            body = &inner.body;
        }
        let scope = scope.with_ctes(&ctes);
        let order_outer = match body {
            SetExpr::Select(select) => StarScope::with_outer(
                StarScope::from_from(&select.from, scope.ctes),
                scope.outer_scopes,
            ),
            _ => scope.outer_scopes.to_vec(),
        };
        walk_node_projected(order_by, scope.with_outer(&order_outer), policy, out);
    }
    walk_node_projected(&query.limit_clause, scope, policy, out);
    walk_node_projected(&query.fetch, scope, policy, out);
}
