use super::super::super::{bindings::Runner, Collector};
use super::super::member_path::{is_transparent_wrapper, MemberPath};
use oxc_ast::ast::{Argument, AssignmentTarget, BindingPattern};
use oxc_ast::AstKind;
use oxc_semantic::SymbolId;
use oxc_span::{GetSpan, Span};

mod arrays;
mod assign;
mod exports;
mod primitive;
mod readonly;
mod safe_read;
pub(in super::super) use exports::is_statement_parent;
pub(in super::super) use readonly::{
    is_commonjs_escaped_member, is_destructuring_or_loop_write, is_readonly_condition_parent,
};

pub(in super::super) fn call_arg_position(
    args: &[Argument<'_>],
    span: Span,
) -> Option<(usize, bool)> {
    use std::cmp::Ordering::{Equal, Greater, Less};
    let i = args
        .binary_search_by(
            |a| match (a.span().end < span.start, a.span().start > span.end) {
                (true, _) => Less,
                (_, true) => Greater,
                _ => Equal,
            },
        )
        .ok()?;
    match &args[i] {
        Argument::SpreadElement(spread) if spread.argument.span() == span => Some((i, true)),
        arg if arg.span() == span => Some((i, false)),
        _ => None,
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
    fn is_value_wrapper(
        &self,
        parent: AstKind<'ast>,
        grandparent: Option<AstKind<'ast>>,
        span: Span,
        is_unmutated_array: bool,
    ) -> bool {
        match parent {
            AstKind::ConditionalExpression(c) => {
                c.consequent.span() == span || c.alternate.span() == span
            }
            AstKind::LogicalExpression(l) => l.left.span() == span || l.right.span() == span,
            AstKind::SequenceExpression(s) => {
                s.expressions.last().is_some_and(|e| e.span() == span)
            }
            AstKind::ObjectProperty(p) => p.value.span() == span,
            AstKind::SpreadElement(s) => {
                s.argument.span() == span
                    && match grandparent {
                        Some(AstKind::ObjectExpression(_)) => {
                            self.is_safe_object_spread(&s.argument)
                        }
                        Some(AstKind::ArrayExpression(_)) => is_unmutated_array,
                        _ => false,
                    }
            }
            AstKind::ObjectExpression(obj) => {
                let safety = self.read_constants.fn_cache.object_expr_safety(obj);
                safety.safe_wrapper
                    && (!matches!(grandparent, Some(AstKind::SpreadElement(_)))
                        || safety.plain_literal)
            }
            AstKind::ArrayExpression(_) => true,
            _ => false,
        }
    }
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
        grandparent: Option<AstKind<'ast>>,
        span: Span,
        is_unmutated_array: bool,
    ) -> Option<bool> {
        if self.is_value_wrapper(parent, grandparent, span, is_unmutated_array) {
            Some(is_container_wrapper(parent))
        } else if self.is_passthrough_call(parent, span) {
            Some(true)
        } else {
            None
        }
    }

    fn is_config_export_fn_parent(
        &self,
        mut span: Span,
        mut parents: impl Iterator<Item = AstKind<'ast>>,
    ) -> bool {
        for parent in parents.by_ref() {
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
                    assign.right.span() == span
                        && self.is_clean_exports_assignment(&assign.left)
                        && exports::is_statement_parent(parents)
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
        symbol: SymbolId,
        parent: AstKind<'ast>,
        parents: impl Iterator<Item = AstKind<'ast>>,
        span: Span,
        path: &MemberPath<'ast>,
        in_nested_fn: bool,
    ) -> bool {
        let allow_console = self.is_plain_primitive_symbol(symbol);
        let plain_obj = allow_console || self.is_safe_member_read_symbol(symbol);
        if path.has_member() && !(allow_console || (path.depth() == 1 && plain_obj)) {
            return false;
        }
        match parent {
            AstKind::VariableDeclarator(decl) => {
                decl.init.as_ref().is_some_and(|i| i.span() == span)
                    && match &decl.id {
                        BindingPattern::BindingIdentifier(_) => true,
                        BindingPattern::ObjectPattern(_) => plain_obj,
                        _ => false,
                    }
            }
            AstKind::AssignmentExpression(assign) if assign.right.span() == span => {
                let target_ok = matches!(
                    &assign.left,
                    AssignmentTarget::AssignmentTargetIdentifier(id) if self.bindings.symbol(id).is_some()
                ) || self.is_clean_exports_assignment(&assign.left);
                target_ok && exports::is_statement_parent(parents)
            }
            AstKind::CallExpression(call) if call.callee.span() == span => !path.has_member(),
            AstKind::CallExpression(call) => {
                call_arg_position(&call.arguments, span).is_some()
                    && self.is_readonly_call(call, allow_console)
            }
            AstKind::ExportDefaultDeclaration(_) | AstKind::ExportSpecifier(_) => true,
            AstKind::ReturnStatement(_) => !in_nested_fn || self.is_config_return_callback(parents),
            AstKind::ArrowFunctionExpression(a) if a.is_expression() => {
                !in_nested_fn || self.is_config_export_fn_parent(a.span, parents)
            }
            AstKind::ExpressionStatement(_) => !path.has_member(),
            _ => readonly::is_readonly_condition_parent(parent, span),
        }
    }
}
