//! `try` evaluation: which states reach a handler, a `finally` body, and the enclosing block.
use super::super::model::{NativeLang, StmtIr};
use super::control::{eval_block, fall_through, Engine, FlowOut, FlowState, Mode, Throws};
use super::exits::merge_opt_state;

pub(super) fn eval_try<E: Engine>(
    engine: &mut E,
    stmt: &StmtIr,
    st: &mut E::S,
    throws: Throws<'_, E::S>,
) -> FlowOut<E::S> {
    let StmtIr::Try {
        body,
        handlers,
        catches_all,
        cancel_handlers,
        end_can_throw,
        else_body,
        finally_body,
    } = stmt
    else {
        return FlowOut::normal();
    };
    let cancelled = engine.mode().cancelled;
    if !cancelled && !cancel_handlers.is_empty() {
        let reached = cancel_handlers.iter().map(|&idx| &handlers[idx]);
        eval_cancellation(engine, body, reached, st);
    }
    let mut body_st = st.clone();
    let mut raised = None;
    let body_out = eval_block(engine, body, &mut body_st, false, Some(&mut raised));
    let mut catch_entry = st.clone();
    let completed = body_out.fell_through.then_some(&body_st);
    let ends = completed.into_iter().chain(&body_out.returns);
    for state in ends.filter(|_| *end_can_throw).chain(&raised) {
        catch_entry = E::S::join_states(catch_entry, state.clone());
    }
    let caught = if cancelled {
        !cancel_handlers.is_empty()
    } else {
        *catches_all
    };
    let mut uncaught = if caught { None } else { raised };
    let mut returns = body_out.returns;
    let mut fallthrough = None;
    if body_out.fell_through {
        let out = eval_block(engine, else_body, &mut body_st, false, Some(&mut uncaught));
        merge_opt_state(&mut returns, out.returns);
        fallthrough = out.fell_through.then_some(body_st);
    }
    let outer_settled = engine.mode().settled.clone();
    settle(engine, [&mut catch_entry]);
    for (idx, handler) in handlers.iter().enumerate() {
        if cancelled && !cancel_handlers.contains(&idx) {
            continue;
        }
        let mut state = catch_entry.clone();
        let out = eval_block(engine, handler, &mut state, false, Some(&mut uncaught));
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
            let raised = Some(&mut finally_raised);
            let out = eval_block(engine, finally_body, &mut state, false, raised);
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

/// Runs the handlers that a Python cancellation, interrupt or exit reaches with what is held
/// after an inner `except Exception` let it past. Only what they report counts: the code after
/// the statement starts from the ordinary run.
fn eval_cancellation<'a, E: Engine>(
    engine: &mut E,
    body: &[StmtIr],
    handlers: impl Iterator<Item = &'a Vec<StmtIr>>,
    st: &E::S,
) {
    let mut raised = None;
    engine.mode().cancelled = true;
    let _ = eval_block(engine, body, &mut st.clone(), false, Some(&mut raised));
    engine.mode().cancelled = false;
    let Some(mut raised) = raised else {
        return;
    };
    let outer_settled = engine.mode().settled.clone();
    settle(engine, [&mut raised]);
    for handler in handlers {
        let _ = eval_block(engine, handler, &mut raised.clone(), false, None);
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

/// The state that an error can carry from before `stmt`. Swift marks each throwing call with
/// `try`. Elsewhere any call or computed value can throw, but it is taken to succeed while a
/// handler or `finally` body still has to release what was held when it began. A compound
/// statement throws through its parts, and a release that fails is still taken to end the hold.
pub(super) fn raised_before<S: FlowState>(mode: &Mode, stmt: &StmtIr, st: &S) -> Option<S> {
    let marks_calls = mode.lang == NativeLang::Swift;
    let marked = match stmt {
        StmtIr::Throw => true,
        StmtIr::MayThrow => marks_calls,
        StmtIr::Release { .. }
        | StmtIr::Absent { .. }
        | StmtIr::ReturnsNil { .. }
        | StmtIr::Copy { .. }
        | StmtIr::Defer { .. }
        | StmtIr::Block { .. }
        | StmtIr::Branch { .. }
        | StmtIr::Loop { .. }
        | StmtIr::Try { .. }
        | StmtIr::Return => return None,
        _ if marks_calls => return None,
        _ => false,
    };
    let mut state = st.clone();
    if !marked {
        state.held_mut().retain(|id, _| !mode.settled.contains(id));
    } else if mode.cancelled {
        // Only a handler raises a cancellation again. Another `raise` is an ordinary error.
        state.held_mut().retain(|id, _| mode.settled.contains(id));
    }
    Some(state)
}
