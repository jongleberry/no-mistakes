use super::{walk_statements, Exit, Guard, PathState, PendingExit};
use oxc_ast::ast::{BindingPattern, TryStatement};

pub(super) fn walk_statement(stmt: &TryStatement<'_>, guard: &Guard<'_>, state: &mut PathState) {
    let mut body = state.branch();
    let guarded = Guard {
        in_try: true,
        ..guard.clone()
    };
    let guard = &guarded;
    walk_statements(&stmt.block.body, guard, &mut body);
    if let Some(handler) = &stmt.handler {
        body.pending.retain(|exit| exit.kind != Exit::Throw);
        let mut catch_state = state.branch();
        if handler
            .param
            .as_ref()
            .is_some_and(|param| !matches!(param.pattern, BindingPattern::BindingIdentifier(_)))
        {
            catch_state.pending.push(PendingExit::throw_unknown());
        }
        let mut caught = guard.clone();
        if let Some(param) = &handler.param {
            for id in param.pattern.get_binding_identifiers() {
                caught.blocked.push(id.name.to_string());
            }
        }
        walk_statements(&handler.body.body, &caught, &mut catch_state);
        body.merge(catch_state);
    }
    if let Some(finalizer) = &stmt.finalizer {
        // Every abrupt exit runs finally, including paths that bypassed release.
        let normal_released = body.released;
        body.released &= body.pending.is_empty();
        let mut pending = std::mem::take(&mut body.pending);
        for exit in &mut pending {
            if matches!(exit.kind, Exit::Break(_) | Exit::Continue(_)) {
                exit.end = exit.end.max(finalizer.span.end);
            }
        }
        walk_statements(&finalizer.body, guard, &mut body);
        if !body.released {
            body.pending.extend(pending);
        }
        body.released |= normal_released;
    }
    state.released = body.released;
    state.absorb(body);
}

#[cfg(test)]
#[path = "extract_held_client_closure_try_tests.rs"]
mod tests;
