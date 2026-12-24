//! Places that set a header, where the name decides whether the browser
//! enforces the value.
use super::csp_strings::{
    property_is_report_only, report_only_result, sets_csp_header, target_is_report_only,
    CspExprResult,
};
use super::OriginVisitor;
use oxc_ast::ast::{AssignmentExpression, CallExpression, ObjectProperty};
use oxc_ast_visit::{walk, Visit};
use oxc_span::{GetSpan, Span};

/// The arguments of a call. In a chain, the callee holds the earlier calls.
pub(super) fn argument_span(call: &CallExpression<'_>) -> Span {
    Span::new(call.callee.span().end, call.span.end)
}

impl OriginVisitor<'_> {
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

    /// In `res.set(name, value).set(name, value)` the first call is the callee
    /// of the second, and it sets a header of its own.
    pub(super) fn apply_call_result(&mut self, result: CspExprResult, call: &CallExpression<'_>) {
        if matches!(result, CspExprResult::Ignored) || !sets_csp_header(call) {
            self.apply_csp_result(result, |this| walk::walk_call_expression(this, call));
            return;
        }
        self.visit_expression(&call.callee);
        self.apply_csp_result(result, |this| this.visit_arguments(&call.arguments));
    }
}
