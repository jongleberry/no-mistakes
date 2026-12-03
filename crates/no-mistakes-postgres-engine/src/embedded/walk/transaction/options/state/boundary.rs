mod escape;

use super::{unwrap_ts_wrappers, Expression, ScopeVisitor};
use oxc_ast::ast::{CallExpression, IdentifierReference};

pub(in crate::embedded::walk::transaction) fn end_alias(
    visitor: &mut ScopeVisitor<'_>,
    id: &IdentifierReference<'_>,
    call: &CallExpression<'_>,
) -> Option<Option<std::num::NonZeroU32>> {
    let identity = visitor
        .lookup(id.name.as_str())
        .and_then(|binding| binding.value_identity)?;
    let captured = visitor.transaction_options.aliases.get(&identity)?;
    if captured.callable && !matches!(unwrap_ts_wrappers(&call.callee), Expression::Identifier(_)) {
        return None;
    }
    let identity = visitor.scopes.iter_mut().rev().find_map(|scope| {
        let binding = scope.get_mut(&captured.name)?;
        (binding.value_identity == Some(captured.identity))
            .then(|| binding.value_identity.take())
            .flatten()
    });
    super::super::super::super::transaction_flow::complete_boundary(visitor, call, identity);
    Some(identity)
}

pub(super) fn mutate(visitor: &mut ScopeVisitor<'_>, expression: &Expression<'_>) {
    escape::mutate(visitor, expression);
}

pub(in crate::embedded::walk::transaction) fn callable(
    visitor: &ScopeVisitor<'_>,
    expression: &Expression<'_>,
) -> bool {
    if visitor.transaction_options.aliases.is_empty() {
        return false;
    }
    let Expression::Identifier(id) = unwrap_ts_wrappers(expression) else {
        return false;
    };
    visitor
        .lookup(id.name.as_str())
        .and_then(|binding| binding.value_identity)
        .and_then(|identity| visitor.transaction_options.aliases.get(&identity))
        .is_some_and(|captured| captured.callable)
}
