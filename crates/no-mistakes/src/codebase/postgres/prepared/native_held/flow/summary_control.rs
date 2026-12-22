//! Control-flow adapters and loop evaluation sharing `flow/control.rs`.
use super::super::model::{NativeLang, Site, StmtIr};
use super::control::{eval_branch_with, eval_try_with, FlowOut};
use super::eval_block;
use super::state::{HandleTarget, HelperSummary, State};
use super::summary::{eval_summary_block, eval_summary_block_with_throw};
use super::summary_state::SummaryState;
use std::collections::BTreeMap;

pub(super) fn eval_loop(
    lang: NativeLang,
    body: &[StmtIr],
    st: &mut State,
    sites: &mut Vec<Site>,
) -> FlowOut {
    let base = st.clone();
    let mut iter1 = base.clone();
    let out1 = eval_block(lang, body, &mut iter1, sites, false);
    let mut out = FlowOut::normal();
    out.merge_returns(out1.returns);
    let entry2 = if out1.fell_through {
        State::join(base.clone(), iter1)
    } else {
        base.clone()
    };
    if entry2.held != base.held
        || entry2.pools != base.pools
        || entry2.non_pools != base.non_pools
        || entry2.handles != base.handles
    {
        let mut iter2 = entry2.clone();
        let out2 = eval_block(lang, body, &mut iter2, sites, false);
        out.merge_returns(out2.returns);
        *st = if out2.fell_through {
            State::join(entry2, iter2)
        } else {
            entry2
        };
    } else {
        *st = entry2;
    }
    out
}

pub(super) fn eval_summary_branch(
    arms: &[Vec<StmtIr>],
    exhaustive: bool,
    st: &mut SummaryState,
    known: &BTreeMap<String, HelperSummary>,
    out: &mut HelperSummary,
) -> FlowOut<SummaryState> {
    eval_branch_with(arms, exhaustive, st, |b, s| {
        eval_summary_block(b, s, false, known, out)
    })
}

pub(super) fn eval_summary_try(
    stmt: &StmtIr,
    st: &mut SummaryState,
    known: &BTreeMap<String, HelperSummary>,
    out: &mut HelperSummary,
) -> FlowOut<SummaryState> {
    eval_try_with(stmt, st, |b, s, throw_acc| {
        eval_summary_block_with_throw(b, s, false, known, out, throw_acc)
    })
}

pub(super) fn release_summary_scoped(
    st: &mut SummaryState,
    id: Option<usize>,
    binding: Option<&str>,
    prev: Option<HandleTarget>,
) {
    if let Some(cid) = id {
        st.held.remove(&cid);
    }
    if let Some(b) = binding {
        st.handles.remove(b);
        if let Some(old) = prev {
            st.handles.insert(b.to_owned(), old);
        }
    }
}
