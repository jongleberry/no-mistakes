use super::{CallExpression, EmbeddedSqlCall, ScopeVisitor};

pub(in crate::embedded::walk) fn annotate_execution_location(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    fact: &mut EmbeddedSqlCall,
    owner: u32,
) {
    fact.execution_scope = owner;
    fact.execution_range = (call.span.start, call.span.end);
    fact.result_type_range = call
        .type_arguments
        .as_ref()
        .map(|types| (types.span.start, types.span.end));
    fact.execution_try = visitor.caught_try.map(|(start, depth)| {
        (
            start,
            depth == visitor.control_depth
                && visitor.loop_depth == 0
                && !visitor.exited_functions.contains(&owner),
        )
    });
}

pub(in crate::embedded::walk) fn execution_unconditional(
    visitor: &ScopeVisitor<'_>,
    owner: u32,
) -> bool {
    visitor.control_depth == 0
        && visitor.loop_depth == 0
        && visitor.caught_effect_depth == 0
        && !visitor.exited_functions.contains(&owner)
}

pub(in crate::embedded::walk) fn execution_scope(visitor: &ScopeVisitor<'_>) -> u32 {
    visitor
        .member_query_proof
        .function_ids
        .last()
        .copied()
        .unwrap_or(0)
}
