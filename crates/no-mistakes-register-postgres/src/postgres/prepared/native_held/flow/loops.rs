//! Loop evaluation for the direct engine.
use super::super::model::StmtIr;
use super::control::{eval_block, FlowOut, Throws};
use super::exits::merge_opt_state;
use super::state::State;
use super::Direct;

impl Direct<'_> {
    /// Runs the body again when its first run changes what a later iteration starts from.
    pub(super) fn eval_loop(
        &mut self,
        body: &[StmtIr],
        st: &mut State,
        mut throws: Throws<'_, State>,
    ) -> FlowOut<State> {
        let mut out = FlowOut::normal();
        for _ in 0..2 {
            let entry = st.clone();
            let mut iteration = entry.clone();
            let step = eval_block(self, body, &mut iteration, false, throws.as_deref_mut());
            merge_opt_state(&mut out.returns, step.returns);
            if !step.fell_through {
                break;
            }
            *st = State::join(entry.clone(), iteration);
            if st.held == entry.held
                && st.pools == entry.pools
                && st.non_pools == entry.non_pools
                && st.handles == entry.handles
            {
                break;
            }
        }
        out
    }
}
