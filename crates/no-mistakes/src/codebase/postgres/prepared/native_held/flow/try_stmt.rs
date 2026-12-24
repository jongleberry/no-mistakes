//! `try` evaluation: which states reach a handler, a `finally` body, and the enclosing block.
use super::super::model::{Handler, StmtIr};
use super::control::{eval_block, fall_through, Engine, FlowOut, FlowState, Throws};
use super::exits::merge_opt_state;
use std::collections::BTreeSet;

pub(super) fn eval_try<E: Engine>(
    engine: &mut E,
    stmt: &StmtIr,
    st: &mut E::S,
    throws: Throws<'_, E::S>,
) -> FlowOut<E::S> {
    let StmtIr::Try {
        body,
        handlers,
        end_can_throw,
        else_body,
        finally_body,
    } = stmt
    else {
        return FlowOut::normal();
    };
    let cancelled = engine.mode().cancelled;
    let caught = if cancelled {
        handlers.iter().any(|handler| handler.takes_cancellation)
    } else {
        handlers.iter().any(Handler::catches_all)
    };
    if !cancelled {
        eval_cancellation(engine, body, handlers, st);
    }
    let outer_undecided = engine.mode().undecided.clone();
    let mut body_st = st.clone();
    let mut raised = None;
    let body_out = eval_block(engine, body, &mut body_st, false, Some(&mut raised));
    let completed = body_out.fell_through.then_some(&body_st);
    let ends = completed.into_iter().chain(&body_out.returns);
    let ends = ends.filter(|_| *end_can_throw);
    let mut errors = None;
    for state in ends.chain(&raised).chain(&body_out.undecided) {
        merge_opt_state(&mut errors, Some(state.clone()));
    }
    let mut catch_entry = with_entry(st, errors, &engine.mode().settled);
    // A checkout from before the `try` is held by its body as much as one of its own statements.
    let mut seen = body_out.seen;
    seen.extend(st.held_mut().keys());
    let mut uncaught = raised.filter(|_| !caught);
    if caught {
        engine.mode().undecided = outer_undecided;
    } else if let Some(state) = &mut uncaught {
        go_past(state, handlers);
    }
    let mut returns = body_out.returns;
    let mut fallthrough = None;
    if body_out.fell_through {
        let out = eval_block(engine, else_body, &mut body_st, false, Some(&mut uncaught));
        merge_opt_state(&mut returns, out.returns);
        fallthrough = out.fell_through.then_some(body_st);
    }
    let outer_settled = engine.mode().settled.clone();
    settle(engine, [&mut catch_entry]);
    for handler in handlers {
        if cancelled && !handler.takes_cancellation {
            continue;
        }
        let mut state = catch_entry.clone();
        enter(&mut state, handler, &seen);
        let body = &handler.body;
        let out = eval_cleanup(engine, body, &mut state, &outer_settled, &mut uncaught);
        merge_opt_state(&mut returns, out.returns);
        if out.fell_through {
            merge_opt_state(&mut fallthrough, Some(state));
        }
    }
    if !finally_body.is_empty() {
        let exits = [&mut fallthrough, &mut returns, &mut uncaught];
        settle(engine, exits.into_iter().flatten());
        let mut finally_returns = None;
        let mut finally_raised = None;
        let mut run = |exit: Option<E::S>| {
            let mut state = exit?;
            let raised = &mut finally_raised;
            let out = eval_cleanup(engine, finally_body, &mut state, &outer_settled, raised);
            merge_opt_state(&mut finally_returns, out.returns);
            out.fell_through.then_some(state)
        };
        fallthrough = run(fallthrough);
        returns = run(returns);
        uncaught = run(uncaught);
        merge_opt_state(&mut returns, finally_returns);
        merge_opt_state(&mut uncaught, finally_raised);
    }
    engine.mode().settled = outer_settled;
    if let Some(acc) = throws {
        merge_opt_state(acc, uncaught);
    }
    fall_through(fallthrough, returns, st)
}

/// Runs a handler or `finally` body. A call in it was taken to succeed because the body still had
/// a release to make. Where the body ends without one, that call is undecided.
fn eval_cleanup<E: Engine>(
    engine: &mut E,
    body: &[StmtIr],
    state: &mut E::S,
    outer_settled: &BTreeSet<usize>,
    raised: &mut Option<E::S>,
) -> FlowOut<E::S> {
    let outer = std::mem::take(&mut engine.mode().assumed);
    let mut out = eval_block(engine, body, state, false, Some(raised));
    let assumed = std::mem::replace(&mut engine.mode().assumed, outer);
    let end = out.fell_through.then_some(state);
    let mut kept = BTreeSet::new();
    for exit in end.into_iter().chain(&mut out.returns) {
        kept.extend(exit.held_mut().keys());
    }
    for id in &assumed & &kept {
        let mode = engine.mode();
        if outer_settled.contains(&id) {
            mode.assumed.insert(id);
        } else {
            mode.undecided.insert(id);
        }
    }
    out
}

/// Adds the state before the `try` to what its errors carry. It is no error of its own, so it holds
/// only what an error or an enclosing handler holds, and takes the types that errors went past.
fn with_entry<S: FlowState>(st: &S, errors: Option<S>, settled: &BTreeSet<usize>) -> S {
    let mut entry = st.clone();
    let Some(mut errors) = errors else {
        return entry;
    };
    let held = errors.held_mut();
    let carried = |id: &usize| held.contains_key(id) || settled.contains(id);
    entry.held_mut().retain(|id, _| carried(id));
    entry.deferred_mut().passed = errors.deferred_mut().passed.clone();
    S::join_states(entry, errors)
}

/// Notes the types that would have stopped the error in `state` at one of these handlers.
fn go_past<S: FlowState>(state: &mut S, handlers: &[Handler]) {
    let whole = handlers.iter().filter(|handler| !handler.filtered);
    let types: BTreeSet<_> = whole.flat_map(|h| h.types.iter().flatten()).collect();
    let held: Vec<_> = state.held_mut().keys().copied().collect();
    for id in held {
        let passed = state.deferred_mut().passed.entry(id).or_default();
        passed.extend(types.iter().copied().cloned());
    }
}

/// Drops the checkouts that no error of the handler's types carries. An inner handler for the same
/// types took such an error. Other types may be related, so there a checkout counts only when a
/// statement of the `try` body itself left it held.
fn enter<S: FlowState>(state: &mut S, handler: &Handler, seen: &BTreeSet<usize>) {
    let passed = std::mem::take(&mut state.deferred_mut().passed);
    let Some(types) = &handler.types else {
        return;
    };
    state.held_mut().retain(|id, _| match passed.get(id) {
        Some(taken) if !taken.is_empty() => {
            seen.contains(id) && !types.iter().all(|name| taken.contains(name))
        }
        _ => true,
    });
}

/// Runs the handlers that a Python cancellation, interrupt or exit reaches with what is held
/// after an inner `except Exception` let it past. Only what they report counts: the code after
/// the statement starts from the ordinary run.
fn eval_cancellation<E: Engine>(engine: &mut E, body: &[StmtIr], handlers: &[Handler], st: &E::S) {
    let mut reached = handlers.iter().filter(|h| h.takes_cancellation).peekable();
    if reached.peek().is_none() {
        return;
    }
    let mut raised = None;
    engine.mode().cancelled = true;
    let _ = eval_block(engine, body, &mut st.clone(), false, Some(&mut raised));
    engine.mode().cancelled = false;
    let Some(mut raised) = raised else {
        return;
    };
    let outer_settled = engine.mode().settled.clone();
    settle(engine, [&mut raised]);
    for handler in reached {
        let _ = eval_block(engine, &handler.body, &mut raised.clone(), false, None);
    }
    engine.mode().settled = outer_settled;
}

/// Notes what is held where a handler or `finally` body begins.
fn settle<'a, E: Engine>(engine: &mut E, entries: impl IntoIterator<Item = &'a mut E::S>)
where
    E::S: 'a,
{
    for entry in entries {
        engine.mode().settled.extend(entry.held_mut().keys());
    }
}
