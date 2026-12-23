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
        end_can_throw,
        else_body,
        finally_body,
    } = stmt
    else {
        return FlowOut::normal();
    };
    let outer_cleanup = std::mem::replace(&mut engine.mode().cleaning_up, false);
    let mut body_st = st.clone();
    let mut raised = None;
    let body_out = eval_block(engine, body, &mut body_st, false, Some(&mut raised));
    let mut catch_entry = st.clone();
    let completed = body_out.fell_through.then_some(&body_st);
    let ends = completed.into_iter().chain(&body_out.returns);
    for state in ends.filter(|_| *end_can_throw).chain(&raised) {
        catch_entry = E::S::join_states(catch_entry, state.clone());
    }
    let mut uncaught = if *catches_all { None } else { raised };
    let mut returns = body_out.returns;
    let mut fallthrough = None;
    if body_out.fell_through {
        let out = eval_block(engine, else_body, &mut body_st, false, Some(&mut uncaught));
        merge_opt_state(&mut returns, out.returns);
        fallthrough = out.fell_through.then_some(body_st);
    }
    engine.mode().cleaning_up = true;
    for handler in handlers {
        let mut state = catch_entry.clone();
        let out = eval_block(engine, handler, &mut state, false, Some(&mut uncaught));
        merge_opt_state(&mut returns, out.returns);
        if out.fell_through {
            merge_opt_state(&mut fallthrough, Some(state));
        }
    }
    if !finally_body.is_empty() {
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
    engine.mode().cleaning_up = outer_cleanup;
    if let Some(acc) = throws {
        merge_opt_state(acc, uncaught);
    }
    fall_through(fallthrough, returns, st)
}

/// Whether an error can leave the state from before `stmt`. Swift marks each throwing call with
/// `try`. Elsewhere any call or computed value can throw, except in a handler or `finally` body,
/// where a call that runs before the release is taken to succeed. A compound statement throws
/// through its parts, and a release that fails is still taken to end the hold.
pub(super) fn may_throw(mode: &Mode, stmt: &StmtIr) -> bool {
    let marks_calls = mode.lang == NativeLang::Swift;
    match stmt {
        StmtIr::Throw => true,
        StmtIr::MayThrow => marks_calls || !mode.cleaning_up,
        StmtIr::Release { .. }
        | StmtIr::Absent { .. }
        | StmtIr::ReturnsSet { .. }
        | StmtIr::Copy { .. }
        | StmtIr::Defer { .. }
        | StmtIr::Block { .. }
        | StmtIr::Branch { .. }
        | StmtIr::Loop { .. }
        | StmtIr::Try { .. }
        | StmtIr::Return => false,
        _ => !marks_calls && !mode.cleaning_up,
    }
}
