//! Branch and try/finally evaluation for same-file helper summaries.
use super::super::model::StmtIr;
use super::state::HelperSummary;
use super::summary::eval_summary_block;
use super::summary_state::SummaryState;
use std::collections::BTreeMap;

pub(super) fn eval_summary_branch(
    arms: &[Vec<StmtIr>],
    exhaustive: bool,
    st: &mut SummaryState,
    known: &BTreeMap<String, HelperSummary>,
    out: &mut HelperSummary,
) -> bool {
    let base = st.clone();
    let mut joined = None;
    for arm in arms {
        let mut branch = base.clone();
        if eval_summary_block(arm, &mut branch, false, known, out) {
            merge_opt(&mut joined, branch);
        }
    }
    if !exhaustive {
        merge_opt(&mut joined, base);
    }
    if let Some(next) = joined {
        *st = next;
        true
    } else {
        false
    }
}

pub(super) fn eval_summary_try(
    stmt: &StmtIr,
    st: &mut SummaryState,
    known: &BTreeMap<String, HelperSummary>,
    out: &mut HelperSummary,
) -> bool {
    let StmtIr::Try {
        body,
        handlers,
        else_body,
        finally_body,
    } = stmt
    else {
        return true;
    };
    let entry = st.clone();
    let mut body_st = entry.clone();
    let fell_through = eval_summary_block(body, &mut body_st, false, known, out);
    let catch_entry = SummaryState::join(entry, body_st.clone());
    let mut joined = None;
    if fell_through
        && (else_body.is_empty() || eval_summary_block(else_body, &mut body_st, false, known, out))
    {
        merge_opt(&mut joined, body_st);
    }
    for handler in handlers {
        let mut h_st = catch_entry.clone();
        if eval_summary_block(handler, &mut h_st, false, known, out) {
            merge_opt(&mut joined, h_st);
        }
    }
    if let Some(mut ft) = joined {
        let fin_ft =
            finally_body.is_empty() || eval_summary_block(finally_body, &mut ft, false, known, out);
        *st = ft;
        fin_ft
    } else {
        false
    }
}

fn merge_opt(dst: &mut Option<SummaryState>, src: SummaryState) {
    *dst = Some(match dst.take() {
        None => src,
        Some(acc) => SummaryState::join(acc, src),
    });
}
