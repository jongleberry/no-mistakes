use super::super::ScopeVisitor;
use oxc_span::Span;

/// The transaction a configured factory bound to `name`, returned or passed to
/// a callback. A parameter that is only typed as a transaction belongs to the
/// caller, so it does not count.
pub(in crate::embedded::walk) fn factory_transaction(
    visitor: &ScopeVisitor<'_>,
    name: &str,
    position: u32,
) -> Option<Span> {
    super::super::transaction_flow::scoped_transaction(visitor, name, position).filter(|span| {
        visitor.scoped.transaction_callbacks.contains(&span.start)
            || !visitor.scoped.transaction_parameters.contains(&span.start)
    })
}
