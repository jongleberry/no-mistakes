use super::super::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{CallExpression, Expression};
use std::borrow::Cow;

fn static_member_key<'e>(expr: &'e Expression<'_>) -> Option<Cow<'e, str>> {
    match unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(literal) => Some(no_mistakes_ts_facts::ast::js_literal(literal)),
        Expression::TemplateLiteral(template)
            if template.expressions.is_empty() && template.quasis.len() == 1 =>
        {
            Some(no_mistakes_ts_facts::ast::template_quasi_text(
                &template.quasis[0],
            ))
        }
        _ => None,
    }
}

fn member_target<'e, 'a>(
    expr: &'e Expression<'a>,
) -> Option<(&'e Expression<'a>, Option<Cow<'e, str>>)> {
    match unwrap_ts_wrappers(expr) {
        Expression::StaticMemberExpression(member) => Some((
            &member.object,
            Some(Cow::Borrowed(member.property.name.as_str())),
        )),
        Expression::ComputedMemberExpression(member) => {
            Some((&member.object, static_member_key(&member.expression)))
        }
        _ => None,
    }
}

pub(in crate::embedded::walk) fn is_proven_namespace_executor(
    visitor: &ScopeVisitor<'_>,
    expr: &Expression<'_>,
) -> bool {
    let Some((receiver, Some(name))) = member_target(expr) else {
        return false;
    };
    visitor.proven_executor(receiver)
        && visitor.namespace_expression(receiver)
        && visitor
            .executor_options
            .selects_executor_name(name.as_ref())
}

pub(super) fn may_be_configured_namespace(
    visitor: &ScopeVisitor<'_>,
    expr: &Expression<'_>,
) -> bool {
    if visitor.namespace_expression(expr) {
        return true;
    }
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(identifier) => {
            let name = identifier.name.as_str();
            visitor
                .scopes
                .iter()
                .enumerate()
                .rev()
                .find(|(_, scope)| scope.contains_key(name))
                .is_some_and(|(index, _)| visitor.namespace_proofs[index].contains(name))
        }
        Expression::ConditionalExpression(branch) => {
            may_be_configured_namespace(visitor, &branch.consequent)
                || may_be_configured_namespace(visitor, &branch.alternate)
        }
        Expression::LogicalExpression(branch) => {
            may_be_configured_namespace(visitor, &branch.right)
                || (branch.operator != oxc_ast::ast::LogicalOperator::And
                    && may_be_configured_namespace(visitor, &branch.left))
        }
        _ => false,
    }
}

pub(super) fn record_unread_call(visitor: &mut ScopeVisitor<'_>, call: &CallExpression<'_>) {
    let line = byte_offset_to_line(visitor.source, call.span.start as usize);
    visitor.member_query_proof.unread_executor_lines.push(line);
}

pub(super) fn record_namespace_member_call(
    visitor: &mut ScopeVisitor<'_>,
    call: &CallExpression<'_>,
) -> bool {
    let Some((receiver, property)) = member_target(&call.callee) else {
        return false;
    };
    if visitor.proven_executor(receiver) && visitor.namespace_expression(receiver) {
        match property {
            Some(name) => {
                if visitor
                    .executor_options
                    .selects_executor_name(name.as_ref())
                {
                    let sequence = super::push_confirmed(visitor, call, name.into_owned());
                    visitor.note_member_call(sequence, call, receiver);
                }
            }
            None => {
                if visitor.executor_options.has_selected_executor_names() {
                    record_unread_call(visitor, call);
                }
            }
        }
        return true;
    }
    if may_be_configured_namespace(visitor, receiver) {
        let selected = match property.as_deref() {
            Some(name) => visitor.executor_options.selects_executor_name(name),
            None => visitor.executor_options.has_selected_executor_names(),
        };
        if selected {
            record_unread_call(visitor, call);
            return true;
        }
    }
    false
}
