use super::{source_identity, EmbeddedSqlCall, ScopeVisitor};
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
    let Some(index) = visitor.relative_executor_proof(receiver) else {
        return &[];
    };
    let binding = &visitor.provisional[index as usize];
    let name = identifier.name.as_str();
    if !visitor
        .scoped
        .transaction_isolation
        .contains_key(&binding.start)
        || visitor.append_crosses_function(name)
    {
        return &[];
    }
    let Some(identity) = source_identity(binding.start) else {
        return &[];
    };
    if visitor.lookup(name).and_then(|state| state.value_identity) != Some(identity) {
        return &[];
    }
    if visitor.transaction_options.mutated.contains(&identity) {
        return &binding.owners;
    }
    call.transaction_id = Some(binding.start);
    call.transaction_line = Some(byte_offset_to_line(visitor.source, binding.start as usize));
    call.executor_transaction_known = true;
    &binding.owners
}
