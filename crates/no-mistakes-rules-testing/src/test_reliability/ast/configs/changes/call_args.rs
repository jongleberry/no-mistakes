use super::super::super::{bindings::Runner, Collector};
use super::super::member_path::{is_transparent_wrapper, MemberPath};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, AssignmentTarget, CallExpression, Expression};
use oxc_ast::AstKind;
use oxc_span::{GetSpan, Span};

mod primitive;
mod readonly;
pub(in super::super) use readonly::{is_commonjs_escaped_member, is_readonly_member_call};

fn call_arg_position(args: &[Argument<'_>], span: Span) -> Option<(usize, bool)> {
    args.iter().enumerate().find_map(|(i, arg)| match arg {
        Argument::SpreadElement(spread) if spread.argument.span() == span => Some((i, true)),
        _ if arg.span() == span => Some((i, false)),
        _ => None,
    })
}

fn is_value_wrapper(parent: AstKind<'_>, span: Span) -> bool {
    match parent {
        AstKind::ConditionalExpression(c) => {
            c.consequent.span() == span || c.alternate.span() == span
        }
        AstKind::LogicalExpression(l) => l.left.span() == span || l.right.span() == span,
        AstKind::SequenceExpression(s) => s.expressions.last().is_some_and(|e| e.span() == span),
        AstKind::ObjectProperty(p) => p.value.span() == span,
        AstKind::SpreadElement(s) => s.argument.span() == span,
        AstKind::ObjectExpression(_) | AstKind::ArrayExpression(_) => true,
        _ => false,
    }
}

fn is_container_wrapper(parent: AstKind<'_>) -> bool {
    matches!(
        parent,
        AstKind::ObjectProperty(_)
            | AstKind::SpreadElement(_)
            | AstKind::ObjectExpression(_)
            | AstKind::ArrayExpression(_)
    )
}

impl<'ast> Collector<'_, 'ast> {
    fn is_passthrough_call(&self, parent: AstKind<'ast>, span: Span) -> bool {
        let AstKind::CallExpression(call) = parent else {
            return false;
        };
        let Some((arg_index, _)) = call_arg_position(&call.arguments, span) else {
            return false;
        };
        self.merged_arguments(call, Runner::Playwright).is_some()
            || self.merged_arguments(call, Runner::Vitest).is_some()
            || self.is_object_passthrough(call, arg_index)
    }

    pub(in super::super) fn value_wrapper_kind(
        &self,
        parent: AstKind<'ast>,
        span: Span,
    ) -> Option<bool> {
        if is_value_wrapper(parent, span) {
            Some(is_container_wrapper(parent))
        } else if self.is_passthrough_call(parent, span) {
            Some(true)
        } else {
            None
        }
    }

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
        if is_primitive || !is_commonjs_escaped_member(path) {
            return false;
        }
        call_arg_position(&call.arguments, span).is_some() && !self.is_readonly_call(call)
    }

    pub(super) fn is_exports_assignment_target(&self, target: &AssignmentTarget<'_>) -> bool {
        if matches!(
            target,
            AssignmentTarget::AssignmentTargetIdentifier(id)
                if id.name == "exports" && self.bindings.symbol(id).is_none()
        ) {
            return true;
        }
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

    fn is_config_export_fn_parent(
        &self,
        mut span: Span,
        parents: impl Iterator<Item = AstKind<'ast>>,
    ) -> bool {
        for parent in parents {
            if is_transparent_wrapper(parent) {
                span = parent.span();
                continue;
            }
            return match parent {
                AstKind::ExportDefaultDeclaration(_) => true,
                AstKind::CallExpression(call) => {
                    self.merged_arguments(call, Runner::Playwright).is_some()
                        || self.merged_arguments(call, Runner::Vitest).is_some()
                }
                AstKind::AssignmentExpression(assign) => {
                    assign.right.span() == span && self.is_exports_assignment_target(&assign.left)
                }
                _ => false,
            };
        }
        false
    }

    fn is_config_return_callback(&self, mut parents: impl Iterator<Item = AstKind<'ast>>) -> bool {
        for parent in parents.by_ref() {
            match parent {
                AstKind::Function(f) => return self.is_config_export_fn_parent(f.span, parents),
                AstKind::ArrowFunctionExpression(a) => {
                    return self.is_config_export_fn_parent(a.span, parents);
                }
                _ => {}
            }
        }
        false
    }

    pub(super) fn is_safe_escape_parent(
        &self,
        parent: AstKind<'ast>,
        parents: impl Iterator<Item = AstKind<'ast>>,
        span: Span,
        path: &MemberPath<'ast>,
        in_nested_fn: bool,
    ) -> bool {
        match parent {
            AstKind::VariableDeclarator(decl) => {
                decl.init.as_ref().is_some_and(|i| i.span() == span)
            }
            AstKind::AssignmentExpression(assign) if assign.right.span() == span => {
                matches!(&assign.left, AssignmentTarget::AssignmentTargetIdentifier(id) if self.bindings.symbol(id).is_some())
                    || self.is_exports_assignment_target(&assign.left)
            }
            AstKind::CallExpression(call) if call.callee.span() == span => {
                !path.has_member() || is_readonly_member_call(path)
            }
            AstKind::CallExpression(call) => {
                call_arg_position(&call.arguments, span).is_some() && self.is_readonly_call(call)
            }
            AstKind::ExportDefaultDeclaration(_) | AstKind::ExportSpecifier(_) => true,
            AstKind::ReturnStatement(_) => !in_nested_fn || self.is_config_return_callback(parents),
            AstKind::ArrowFunctionExpression(a) if a.is_expression() => {
                !in_nested_fn || self.is_config_export_fn_parent(a.span, parents)
            }
            AstKind::ExpressionStatement(_) => true,
            _ => readonly::is_readonly_condition_parent(parent, span),
        }
    }
}
