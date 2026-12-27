use super::super::super::Collector;
use super::super::changes::{
    call_arg_position, is_commonjs_escaped_member, is_destructuring_or_loop_write,
    is_readonly_condition_parent, is_statement_parent,
};
use super::super::member_path::MemberPath;
use oxc_ast::ast::{AssignmentTarget, BindingPattern, Expression};
use oxc_ast::AstKind;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::UnaryOperator;

pub(super) struct CommonJsTarget {
    pub(super) span: Span,
    pub(super) is_first_arg: bool,
    pub(super) is_array: bool,
    pub(super) force_opaque: bool,
}

impl CommonJsTarget {
    fn new(span: Span, is_first_arg: bool, is_array: bool, force_opaque: bool) -> Self {
        Self {
            span,
            is_first_arg,
            is_array,
            force_opaque,
        }
    }

    fn opaque(span: Span) -> Self {
        Self::new(span, true, false, true)
    }
}

pub(super) struct CommonJsCtx<'a, 'ast> {
    pub(super) span: Span,
    pub(super) path: &'a MemberPath<'ast>,
    pub(super) chosen_span: Span,
    pub(super) chosen_expr: &'ast Expression<'ast>,
    pub(super) chosen_plain_primitive: bool,
    pub(super) wrapped: bool,
}

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn classify_commonjs_parent(
        &self,
        parent: AstKind<'ast>,
        parents: &[AstKind<'ast>],
        ctx: CommonJsCtx<'_, 'ast>,
        saw_console: &mut Option<Span>,
    ) -> Option<CommonJsTarget> {
        if let Some(direct) = self.direct_commonjs_write(parent, parents, &ctx) {
            return direct;
        }
        if self.is_safe_commonjs_escape(
            parent,
            parents,
            ctx.span,
            ctx.path,
            ctx.chosen_plain_primitive,
            saw_console,
        ) {
            None
        } else {
            Some(CommonJsTarget::opaque(parent.span()))
        }
    }

    fn direct_commonjs_write(
        &self,
        parent: AstKind<'ast>,
        parents: &[AstKind<'ast>],
        ctx: &CommonJsCtx<'_, 'ast>,
    ) -> Option<Option<CommonJsTarget>> {
        match parent {
            AstKind::AssignmentExpression(set) if set.left.span() == ctx.span => {
                if !ctx.path.has_member() && set.span == ctx.chosen_span {
                    Some(
                        (!is_statement_parent(parents.iter().copied()))
                            .then_some(CommonJsTarget::opaque(set.span)),
                    )
                } else {
                    Some(Some(CommonJsTarget::new(
                        set.span,
                        ctx.wrapped,
                        false,
                        false,
                    )))
                }
            }
            AstKind::UpdateExpression(upd) if upd.argument.span() == ctx.span => Some(Some(
                CommonJsTarget::new(upd.span, ctx.wrapped, false, false),
            )),
            AstKind::UnaryExpression(unary) if unary.operator == UnaryOperator::Delete => Some(
                Some(CommonJsTarget::new(unary.span, ctx.wrapped, false, false)),
            ),
            AstKind::CallExpression(call) if call.callee.span() == ctx.span => {
                let target = if ctx.path.is_mutating_call()
                    && self.is_array_receiver_expr(ctx.chosen_expr, ctx.path)
                {
                    CommonJsTarget::new(call.span, ctx.wrapped, true, false)
                } else {
                    CommonJsTarget::opaque(call.span)
                };
                Some(Some(target))
            }
            AstKind::CallExpression(call)
                if !ctx.wrapped && self.mutates_first_arg(call, ctx.span) =>
            {
                Some(Some(CommonJsTarget::new(call.span, true, false, false)))
            }
            _ if is_destructuring_or_loop_write(parent, ctx.span) => Some(Some(
                CommonJsTarget::new(parent.span(), ctx.wrapped, false, false),
            )),
            _ => None,
        }
    }

    fn is_safe_commonjs_escape(
        &self,
        parent: AstKind<'ast>,
        parents: &[AstKind<'ast>],
        span: Span,
        path: &MemberPath<'ast>,
        allow_console: bool,
        saw_console: &mut Option<Span>,
    ) -> bool {
        if !is_commonjs_escaped_member(path) {
            return true;
        }
        match parent {
            AstKind::CallExpression(call) => {
                if call_arg_position(&call.arguments, span).is_none() {
                    return false;
                }
                if self.is_readonly_call(call, false) {
                    return true;
                }
                let ok = allow_console && self.is_readonly_call(call, true);
                if ok {
                    saw_console.get_or_insert(call.span);
                }
                ok
            }
            AstKind::VariableDeclarator(decl) => {
                decl.init.as_ref().is_some_and(|i| i.span() == span)
                    && !matches!(decl.id, BindingPattern::ArrayPattern(_))
                    && !decl
                        .id
                        .get_binding_identifiers()
                        .into_iter()
                        .filter_map(|id| id.symbol_id.get())
                        .any(|sym| self.is_symbol_changed(sym))
            }
            AstKind::AssignmentExpression(assign) if assign.right.span() == span => {
                matches!(
                    &assign.left,
                    AssignmentTarget::AssignmentTargetIdentifier(id)
                        if self.bindings.symbol(id).is_some_and(|sym| !self.is_symbol_changed(sym))
                ) && is_statement_parent(parents.iter().copied())
            }
            AstKind::ExpressionStatement(_) => !path.has_member(),
            _ => is_readonly_condition_parent(parent, span),
        }
    }
}
