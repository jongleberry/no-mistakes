use super::super::super::Collector;
use super::super::member_path::MemberPath;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, AssignmentTarget, CallExpression, Expression, NewExpression};
use oxc_ast::AstKind;
use oxc_span::{GetSpan, Span};

mod readonly;
pub(in super::super) use readonly::is_escaped_member;

fn call_arg_position(args: &[Argument<'_>], span: Span) -> Option<(usize, bool)> {
    args.iter().enumerate().find_map(|(i, arg)| match arg {
        Argument::SpreadElement(spread) if spread.argument.span() == span => Some((i, true)),
        _ if arg.span() == span => Some((i, false)),
        _ => None,
    })
}

pub(in super::super) fn is_value_wrapper(parent: AstKind<'_>, span: Span) -> bool {
    match parent {
        AstKind::ConditionalExpression(c) => {
            c.consequent.span() == span || c.alternate.span() == span
        }
        AstKind::LogicalExpression(l) => l.left.span() == span || l.right.span() == span,
        AstKind::SequenceExpression(s) => s.expressions.last().is_some_and(|e| e.span() == span),
        AstKind::ObjectProperty(p) => p.value.span() == span,
        AstKind::ObjectExpression(_) | AstKind::ArrayExpression(_) => true,
        _ => false,
    }
}

pub(in super::super) fn is_container_wrapper(parent: AstKind<'_>) -> bool {
    matches!(
        parent,
        AstKind::ObjectProperty(_) | AstKind::ObjectExpression(_) | AstKind::ArrayExpression(_)
    )
}

impl<'ast> Collector<'_, 'ast> {
    pub(in super::super) fn mutating_call_arg(
        &self,
        call: &'ast CallExpression<'ast>,
        span: Span,
        path: &MemberPath<'ast>,
        is_primitive: bool,
        wrapped: bool,
    ) -> bool {
        if !wrapped && self.mutates_first_arg(call, span) {
            return true;
        }
        if is_primitive || !is_escaped_member(path) {
            return false;
        }
        let Some((arg_index, _)) = call_arg_position(&call.arguments, span) else {
            return false;
        };
        !self.is_readonly_call(call, arg_index, wrapped)
    }

    pub(super) fn mutating_new_arg(
        &self,
        call: &NewExpression<'ast>,
        span: Span,
        path: &MemberPath<'ast>,
        is_primitive: bool,
    ) -> bool {
        !is_primitive
            && is_escaped_member(path)
            && call_arg_position(&call.arguments, span).is_some()
    }

    pub(super) fn is_exports_assignment_target(&self, target: &AssignmentTarget<'_>) -> bool {
        let Some(member) = target.as_member_expression() else {
            return false;
        };
        let mut last = member.static_property_name().and_then(|n| n.as_str());
        let mut root = unwrap_ts_wrappers(member.object());
        while let Some(inner) = root.as_member_expression() {
            last = inner.static_property_name().and_then(|n| n.as_str());
            root = unwrap_ts_wrappers(inner.object());
        }
        matches!(
            root,
            Expression::Identifier(id)
                if self.bindings.symbol(id).is_none()
                    && (id.name == "exports" || (id.name == "module" && last == Some("exports")))
        )
    }
}
