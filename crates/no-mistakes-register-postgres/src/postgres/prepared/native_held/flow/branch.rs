//! Branch evaluation: which arms can run and what they leave held.
use super::super::model::StmtIr;
use super::control::{eval_block, fall_through, Engine, FlowOut, FlowState, Throws};
use super::exits::merge_opt_state;

pub(super) fn eval_branch<E: Engine>(
    engine: &mut E,
    arms: &[Vec<StmtIr>],
    exhaustive: bool,
    st: &mut E::S,
    mut throws: Throws<'_, E::S>,
) -> FlowOut<E::S> {
    let base = st.clone();
    // Where the return left a name nil, only the arms for that run.
    let nil = st.deferred_mut().returns_nil.clone();
    let is_nil = |arm: &&Vec<StmtIr>| matches!(arm.first(), Some(StmtIr::Absent { handle }) if nil.contains(handle));
    let decided = arms.iter().any(|arm| is_nil(&arm));
    let mut joined = None;
    let mut returns = None;
    for arm in arms.iter().filter(|arm| !decided || is_nil(arm)) {
        let mut branch = base.clone();
        let out = eval_block(engine, arm, &mut branch, false, throws.as_deref_mut());
        merge_opt_state(&mut returns, out.returns);
        if out.fell_through {
            merge_opt_state(&mut joined, Some(branch));
        }
    }
    if !exhaustive && !decided {
        merge_opt_state(&mut joined, Some(base));
    }
    fall_through(joined, returns, st)
}
