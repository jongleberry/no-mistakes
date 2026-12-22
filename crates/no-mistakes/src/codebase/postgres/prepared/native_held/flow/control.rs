//! Shared control-flow evaluation (branches, try/catch/finally) for direct and helper-summary flow.
use super::super::model::{NativeLang, Site, StmtIr};
use super::state::State;
pub(super) use super::summary_control::eval_loop;
use super::summary_state::SummaryState;
use super::{eval_block, eval_block_with_throw};

pub(super) trait FlowState: Clone {
    fn join_states(a: Self, b: Self) -> Self;
}

impl FlowState for State {
    fn join_states(a: Self, b: Self) -> Self {
        Self::join(a, b)
    }
}

impl FlowState for SummaryState {
    fn join_states(a: Self, b: Self) -> Self {
        Self::join(a, b)
    }
}

pub(super) struct FlowOut<S = State> {
    pub(super) fell_through: bool,
    pub(super) returns: Option<S>,
}

impl<S: FlowState> FlowOut<S> {
    pub(super) fn normal() -> Self {
        Self {
            fell_through: true,
            returns: None,
        }
    }

    pub(super) fn merge_returns(&mut self, other: Option<S>) {
        merge_opt_state(&mut self.returns, other);
    }
}

pub(super) fn finish_scope<S: FlowState>(
    out: FlowOut<S>,
    propagates_return: bool,
    st: &mut S,
) -> FlowOut<S> {
    if propagates_return {
        return out;
    }
    if let Some(ret) = out.returns {
        *st = if out.fell_through {
            S::join_states(st.clone(), ret)
        } else {
            ret
        };
    }
    FlowOut::normal()
}

pub(super) fn eval_branch_with<S: FlowState>(
    arms: &[Vec<StmtIr>],
    exhaustive: bool,
    st: &mut S,
    mut run_block: impl FnMut(&[StmtIr], &mut S) -> FlowOut<S>,
) -> FlowOut<S> {
    let base = st.clone();
    let mut joined: Option<S> = None;
    let mut returns: Option<S> = None;
    for arm in arms {
        let mut branch = base.clone();
        let out = run_block(arm, &mut branch);
        merge_opt_state(&mut returns, out.returns);
        if out.fell_through {
            merge_opt_state(&mut joined, Some(branch));
        }
    }
    if !exhaustive {
        merge_opt_state(&mut joined, Some(base));
    }
    if let Some(next) = joined {
        *st = next;
        FlowOut {
            fell_through: true,
            returns,
        }
    } else {
        FlowOut {
            fell_through: false,
            returns,
        }
    }
}

pub(super) fn eval_try_with<S: FlowState>(
    stmt: &StmtIr,
    st: &mut S,
    mut run_block: impl FnMut(&[StmtIr], &mut S, Option<&mut S>) -> FlowOut<S>,
) -> FlowOut<S> {
    let StmtIr::Try {
        body,
        handlers,
        else_body,
        finally_body,
    } = stmt
    else {
        return FlowOut::normal();
    };
    let try_entry = st.clone();
    let mut body_st = try_entry.clone();
    let mut catch_entry = try_entry;
    let body_out = run_block(body, &mut body_st, Some(&mut catch_entry));
    catch_entry = S::join_states(catch_entry, body_st.clone());
    if let Some(ret) = &body_out.returns {
        catch_entry = S::join_states(catch_entry, ret.clone());
    }
    let mut returns = body_out.returns;
    let mut fallthrough = if body_out.fell_through {
        if else_body.is_empty() {
            Some(body_st)
        } else {
            let else_out = run_block(else_body, &mut body_st, None);
            merge_opt_state(&mut returns, else_out.returns);
            else_out.fell_through.then_some(body_st)
        }
    } else {
        None
    };
    for handler in handlers {
        let mut h_st = catch_entry.clone();
        let h_out = run_block(handler, &mut h_st, None);
        merge_opt_state(&mut returns, h_out.returns);
        if h_out.fell_through {
            merge_opt_state(&mut fallthrough, Some(h_st));
        }
    }
    if !finally_body.is_empty() {
        let mut next_returns = None;
        if let Some(mut ft) = fallthrough.take() {
            let fin_out = run_block(finally_body, &mut ft, None);
            merge_opt_state(&mut next_returns, fin_out.returns);
            if fin_out.fell_through {
                fallthrough = Some(ft);
            }
        }
        if let Some(mut ret) = returns.take() {
            let fin_ret = run_block(finally_body, &mut ret, None);
            merge_opt_state(&mut next_returns, fin_ret.returns);
            if fin_ret.fell_through {
                merge_opt_state(&mut next_returns, Some(ret));
            }
        }
        returns = next_returns;
    }
    if let Some(ft) = fallthrough {
        *st = ft;
        FlowOut {
            fell_through: true,
            returns,
        }
    } else {
        FlowOut {
            fell_through: false,
            returns,
        }
    }
}

pub(super) fn eval_try(
    lang: NativeLang,
    stmt: &StmtIr,
    st: &mut State,
    sites: &mut Vec<Site>,
) -> FlowOut {
    eval_try_with(stmt, st, |b, s, throw_acc| {
        eval_block_with_throw(lang, b, s, sites, false, throw_acc)
    })
}

pub(super) fn eval_branch(
    lang: NativeLang,
    arms: &[Vec<StmtIr>],
    exhaustive: bool,
    st: &mut State,
    sites: &mut Vec<Site>,
) -> FlowOut {
    eval_branch_with(arms, exhaustive, st, |b, s| {
        eval_block(lang, b, s, sites, false)
    })
}

pub(super) fn merge_opt_state<S: FlowState>(dst: &mut Option<S>, src: Option<S>) {
    if let Some(s) = src {
        *dst = Some(match dst.take() {
            None => s,
            Some(acc) => S::join_states(acc, s),
        });
    }
}
