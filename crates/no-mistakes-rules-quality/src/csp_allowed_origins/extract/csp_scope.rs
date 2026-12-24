use super::csp_strings::{
    is_dynamic_policy_candidate, property_is_report_only, report_only_result,
    target_is_report_only, CspExprResult,
};
use super::scopes::{collect_direct_lexical_names, collect_hoisted_vars};
use super::url::{record_unanalyzable, record_url_expr};
use super::OriginVisitor;
use crate::csp_allowed_origins::finite::FiniteExpr;
use crate::csp_allowed_origins::{CollectedOrigins, CspDirective, UnanalyzableReason};
use no_mistakes_ts_analysis::text::line_number;
use oxc_ast::ast::{
    Argument, ArrowFunctionExpression, AssignmentExpression, Expression, ObjectProperty, Statement,
    VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;

impl OriginVisitor<'_> {
    pub(super) fn push_statement_scope(&mut self, stmts: &[Statement<'_>], hoist_vars: bool) {
        self.scopes.push_scope();
        let mut names = Vec::new();
        if hoist_vars {
            collect_hoisted_vars(stmts, &mut names);
        }
        collect_direct_lexical_names(stmts, &mut names);
        self.scopes.predeclare_names(names);
    }

    pub(super) fn try_collect_const_conditional(
        &mut self,
        decl: &VariableDeclarator<'_>,
        init: &Expression<'_>,
        is_csp_binding: bool,
    ) -> bool {
        if self.csp_depth != 0 {
            return false;
        }
        let Some(finite) = self.scopes.eval_finite(init) else {
            return false;
        };
        match finite {
            FiniteExpr::Values(values) => {
                if values
                    .iter()
                    .any(|v| super::csp_strings::is_static_csp_policy_string(v))
                {
                    if !values
                        .iter()
                        .all(|v| super::csp_strings::is_static_csp_policy_string(v))
                    {
                        self.collected
                            .csp_unanalyzable
                            .push(line_number(self.source, init.span().start));
                    } else {
                        self.collected.csp_strings.extend(values);
                    }
                    return true;
                }
                false
            }
            deferred => {
                if is_csp_binding || super::csp_strings::expr_has_csp_policy_shape(init) {
                    self.collected.deferred_policies.push(
                        crate::csp_allowed_origins::findings::DeferredPolicy {
                            line: line_number(self.source, decl.span.start),
                            parts: vec![
                                crate::csp_allowed_origins::findings::DeferredPart::Finite {
                                    expr: deferred,
                                    nonce_slot: false,
                                },
                            ],
                            require_policy: true,
                        },
                    );
                    return true;
                }
                false
            }
        }
    }

    pub(super) fn counts(&self) -> (usize, usize) {
        (
            self.collected.csp_strings.len()
                + self.collected.deferred_policies.len()
                + self.collected.csp_report_only,
            self.collected.csp_unanalyzable.len(),
        )
    }

    pub(super) fn note_resolved_binding(&mut self, name: &str, s0: usize, u0: usize) {
        let (strings, unanalyzable) = self.counts();
        if strings > s0 && unanalyzable == u0 {
            self.resolved_bindings.insert(name.to_owned());
        }
    }

    pub(super) fn walk_csp_value_expr(&mut self, expr: &Expression<'_>) {
        let (s0, u0) = self.counts();
        self.visit_expression(expr);
        if self.counts() == (s0, u0) && is_dynamic_policy_candidate(expr, &self.resolved_bindings) {
            self.collected
                .csp_unanalyzable
                .push(line_number(self.source, expr.span().start));
        }
    }

    pub(super) fn walk_csp_arrow(&mut self, arrow: &ArrowFunctionExpression<'_>) {
        if let Some(expr) = arrow.body.as_expression() {
            let prev = std::mem::replace(&mut self.in_csp_fn, false);
            self.scopes.push_scope();
            self.scopes.define_unknown_params(&arrow.params);
            self.walk_csp_value_expr(expr);
            self.scopes.pop_scope();
            self.in_csp_fn = prev;
            return;
        }
        let prev = std::mem::replace(&mut self.in_csp_fn, true);
        let stmts =
            no_mistakes_ts_facts::ast::arrow_function_body_statements(&arrow.body).unwrap_or(&[]);
        self.push_statement_scope(stmts, true);
        self.scopes.define_unknown_params(&arrow.params);
        walk::walk_arrow_function_expression(self, arrow);
        self.scopes.pop_scope();
        self.in_csp_fn = prev;
    }

    pub(super) fn apply_csp_result<W>(&mut self, result: CspExprResult, walk_children: W)
    where
        W: FnOnce(&mut Self),
    {
        match result {
            CspExprResult::Resolved => {
                self.csp_depth += 1;
                walk_children(self);
                self.csp_depth -= 1;
            }
            CspExprResult::Unanalyzable(span) => {
                self.collected
                    .csp_unanalyzable
                    .push(line_number(self.source, span));
                self.csp_depth += 1;
                walk_children(self);
                self.csp_depth -= 1;
            }
            CspExprResult::Ignored => walk_children(self),
        }
    }

    pub(super) fn visit_header_property(&mut self, prop: &ObjectProperty<'_>) {
        self.visit_csp_expr(
            |out| report_only_result(property_is_report_only(prop), out),
            |this| walk::walk_object_property(this, prop),
        );
    }

    pub(super) fn visit_header_assignment(&mut self, expr: &AssignmentExpression<'_>) {
        self.visit_csp_expr(
            |out| report_only_result(target_is_report_only(&expr.left), out),
            |this| walk::walk_assignment_expression(this, expr),
        );
    }

    pub(super) fn visit_csp_expr<T, W>(&mut self, try_collect: T, walk_children: W)
    where
        T: FnOnce(&mut CollectedOrigins) -> CspExprResult,
        W: FnOnce(&mut Self),
    {
        let result = if self.csp_depth == 0 {
            try_collect(&mut self.collected)
        } else {
            CspExprResult::Ignored
        };
        self.apply_csp_result(result, walk_children);
    }

    pub(super) fn record_first_arg(&mut self, args: &[Argument<'_>], directive: CspDirective) {
        let Some(arg) = args.first() else {
            return;
        };
        match arg.as_expression() {
            Some(expr) => {
                record_url_expr(
                    &mut self.collected,
                    self.source,
                    expr,
                    directive,
                    &self.scopes,
                );
            }
            None => record_unanalyzable(
                &mut self.collected,
                self.source,
                arg.span().start,
                UnanalyzableReason::DynamicUrl(directive),
            ),
        }
    }
}
