//! Control-flow evaluation (branches, loops, try/catch/finally) for native held-client flow.
use super::super::model::{NativeLang, Site, StmtIr};
use super::state::State;
use super::{eval_block, eval_block_with_throw};

#[derive(Default)]
pub(super) struct FlowOut {
    pub(super) fell_through: bool,
    pub(super) returns: Option<State>,
}

impl FlowOut {
    pub(super) fn normal() -> Self {
        Self {
            fell_through: true,
            returns: None,
        }
    }

    pub(super) fn merge_returns(&mut self, other: Option<State>) {
        merge_opt_state(&mut self.returns, other);
    }
}

pub(super) fn finish_scope(out: FlowOut, propagates_return: bool, st: &mut State) -> FlowOut {
    if propagates_return {
        return out;
    }
    if let Some(ret) = out.returns {
        *st = if out.fell_through {
            State::join(st.clone(), ret)
        } else {
            ret
        };
    }
    FlowOut::normal()
}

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

pub(super) fn eval_try(
    lang: NativeLang,
    stmt: &StmtIr,
    st: &mut State,
    sites: &mut Vec<Site>,
) -> FlowOut {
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
    let body_out = eval_block_with_throw(
        lang,
        body,
        &mut body_st,
        sites,
        false,
        Some(&mut catch_entry),
    );
    catch_entry = State::join(catch_entry, body_st.clone());
    if let Some(ret) = &body_out.returns {
        catch_entry = State::join(catch_entry, ret.clone());
    }
    let mut returns = body_out.returns;
    let mut fallthrough = if body_out.fell_through {
        if else_body.is_empty() {
            Some(body_st)
        } else {
            let else_out = eval_block(lang, else_body, &mut body_st, sites, false);
            merge_opt_state(&mut returns, else_out.returns);
            else_out.fell_through.then_some(body_st)
        }
    } else {
        None
    };
    for handler in handlers {
        let mut h_st = catch_entry.clone();
        let h_out = eval_block(lang, handler, &mut h_st, sites, false);
        merge_opt_state(&mut returns, h_out.returns);
        if h_out.fell_through {
            merge_opt_state(&mut fallthrough, Some(h_st));
        }
    }
    if !finally_body.is_empty() {
        let mut next_returns = None;
        if let Some(mut ft) = fallthrough.take() {
            let fin_out = eval_block(lang, finally_body, &mut ft, sites, false);
            merge_opt_state(&mut next_returns, fin_out.returns);
            if fin_out.fell_through {
                fallthrough = Some(ft);
            }
        }
        if let Some(mut ret) = returns.take() {
            let fin_ret = eval_block(lang, finally_body, &mut ret, sites, false);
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

pub(super) fn eval_branch(
    lang: NativeLang,
    arms: &[Vec<StmtIr>],
    exhaustive: bool,
    st: &mut State,
    sites: &mut Vec<Site>,
) -> FlowOut {
    let base = st.clone();
    let mut joined: Option<State> = None;
    let mut returns: Option<State> = None;
    for arm in arms {
        let mut branch = base.clone();
        let out = eval_block(lang, arm, &mut branch, sites, false);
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

fn merge_opt_state(dst: &mut Option<State>, src: Option<State>) {
    if let Some(s) = src {
        *dst = Some(match dst.take() {
            None => s,
            Some(acc) => State::join(acc, s),
        });
    }
}
