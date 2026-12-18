use super::{EmbeddedSqlCall, ScopeVisitor};
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::Expression;

pub(in crate::embedded::walk) fn annotate_pending_receiver<'a>(
    visitor: &'a ScopeVisitor<'_>,
    receiver: &Expression<'_>,
    call: &mut EmbeddedSqlCall,
) -> &'a [u32] {
    if !visitor.executor_options.track_transaction_helpers || call.transaction_id.is_some() {
        return &[];
    }
    let Expression::Identifier(identifier) = unwrap_ts_wrappers(receiver) else {
        return &[];
    };
    let name = identifier.name.as_str();
    let Some(identity) = visitor.lookup(name).and_then(|state| state.value_identity) else {
        return &[];
    };
    let start = identity.get() - 1;
    if !visitor.scoped.transaction_isolation.contains_key(&start)
        || visitor.append_crosses_function(name)
    {
        return &[];
    }
    // A type may independently prove the executor, but only the factory
    // establishes membership in this transaction.
    let owners = if let Some(owners) = visitor.scoped.callback_owners.get(&start) {
        owners
    } else {
        let Some(index) = visitor.relative_executor_proof(receiver) else {
            return &[];
        };
        let binding = &visitor.provisional[index as usize];
        if binding.start != start {
            return &[];
        }
        &binding.owners
    };
    if visitor.transaction_options.mutated.contains(&identity) {
        return owners;
    }
    call.transaction_id = Some(start);
    call.transaction_line = Some(byte_offset_to_line(visitor.source, start as usize));
    call.executor_transaction_known = true;
    owners
}
