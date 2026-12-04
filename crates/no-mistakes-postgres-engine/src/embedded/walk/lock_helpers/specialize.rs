use super::{summary::Query, ScopeVisitor};
use crate::embedded::EmbeddedSqlCall;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};

pub(super) fn enabled(call: &CallExpression<'_>, query: &Query) -> Option<bool> {
    let Some((index, expected)) = query.condition else {
        return Some(true);
    };
    match unwrap_ts_wrappers(call.arguments.get(index)?.as_expression()?) {
        Expression::BooleanLiteral(value) => Some(value.value == expected),
        _ => None,
    }
}

pub(super) fn annotate<'a>(
    visitor: &'a ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    query: &Query,
    fact: &mut EmbeddedSqlCall,
) -> (&'a [u32], bool) {
    let Some(expression) = call
        .arguments
        .get(query.executor)
        .and_then(|arg| arg.as_expression())
    else {
        return (&[], false);
    };
    let receiver = if let Some(property) = &query.option_property {
        let Some(Some(receiver)) =
            super::super::transaction::options::receiver(visitor, expression, property)
        else {
            return (&[], false);
        };
        receiver
    } else {
        match unwrap_ts_wrappers(expression) {
            Expression::StaticMemberExpression(member) if member.property.name == "query" => {
                &member.object
            }
            receiver => receiver,
        }
    };
    super::super::transaction::annotate_receiver(visitor, receiver, call.span.start, fact);
    let deferred = matches!(unwrap_ts_wrappers(receiver),
        Expression::Identifier(id) if visitor.append_crosses_function(id.name.as_str()));
    (
        super::super::transaction::annotate_pending_receiver(visitor, receiver, fact),
        deferred,
    )
}
