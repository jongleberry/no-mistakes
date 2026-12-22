//! Loop, switch, and try/catch/finally evaluation for embedded rollback tracking.
use super::expr::eval_expr;
use super::flow::{Analyzer, ExitStates, FlowState};
use crate::fx::FxHashMap;
use oxc_ast::ast::{Expression, Statement, SwitchStatement, TryStatement};

impl<'a> Analyzer<'a> {
    pub(super) fn eval_loop(
        &mut self,
        test: Option<&Expression<'a>>,
        body: &Statement<'a>,
        update: Option<&Expression<'a>>,
        is_do_while: bool,
        label: Option<&str>,
        state: FlowState,
    ) -> ExitStates {
        let mut run_pass = |entry: FlowState| -> (ExitStates, Option<FlowState>) {
            let mut out = ExitStates::default();
            let body_entry = if !is_do_while {
                let mut t = test.map_or_else(
                    || ExitStates::normal_only(entry.clone()),
                    |e| eval_expr(self, e, entry.clone()),
                );
                out.throw_exit = FlowState::join(out.throw_exit, t.throw_exit.take());
                out.normal = FlowState::join(out.normal, t.normal.clone());
                t.normal
            } else {
                Some(entry.clone())
            };
            let Some(be) = body_entry else {
                return (out, None);
            };
            let mut b = self.eval_statement(body, be);
            let mut cont = FlowState::join(b.normal.take(), b.take_continue(None));
            if let Some(lbl) = label {
                cont = FlowState::join(cont, b.take_continue(Some(lbl)));
            }
            let mut back = match (cont, update) {
                (Some(s), Some(u)) => {
                    let mut u_ex = eval_expr(self, u, s);
                    out.throw_exit = FlowState::join(out.throw_exit, u_ex.throw_exit.take());
                    u_ex.normal
                }
                (c, _) => c,
            };
            if is_do_while {
                if let (Some(s), Some(t)) = (back.take(), test) {
                    let mut t_ex = eval_expr(self, t, s);
                    out.throw_exit = FlowState::join(out.throw_exit, t_ex.throw_exit.take());
                    back = t_ex.normal;
                }
            }
            let mut broken = b.take_break(None);
            if let Some(lbl) = label {
                broken = FlowState::join(broken, b.take_break(Some(lbl)));
            }
            out.normal = FlowState::join(out.normal, FlowState::join(back.clone(), broken));
            out = out.join(b);
            (out, back)
        };
        let (mut res, back) = run_pass(state.clone());
        let next_entry = FlowState::join(Some(state.clone()), back);
        if let Some(ne) = next_entry.filter(|n| n.tx != state.tx) {
            let (res2, _) = run_pass(ne);
            res = res.join(res2);
        }
        res
    }

    pub(super) fn eval_switch(&mut self, sw: &SwitchStatement<'a>, state: FlowState) -> ExitStates {
        let mut disc = eval_expr(self, &sw.discriminant, state);
        let Some(after_disc) = disc.normal.take() else {
            return disc;
        };
        let has_default = sw.cases.iter().any(|c| c.test.is_none());
        let mut fallthrough: Option<FlowState> = None;
        let mut out = ExitStates {
            throw_exit: disc.throw_exit,
            ..ExitStates::default()
        };
        for case in &sw.cases {
            let case_entry = match &case.test {
                Some(t) => {
                    let mut te = eval_expr(self, t, after_disc.clone());
                    out.throw_exit = FlowState::join(out.throw_exit, te.throw_exit.take());
                    te.normal
                }
                None => Some(after_disc.clone()),
            };
            let Some(entry) = FlowState::join(fallthrough.take(), case_entry) else {
                continue;
            };
            let mut ce = self.eval_statements(&case.consequent, entry);
            fallthrough = ce.normal.take();
            out = out.join(ce);
        }
        let broken = out.take_break(None);
        out.normal = FlowState::join(fallthrough, broken);
        if !has_default {
            out.normal = FlowState::join(out.normal, Some(after_disc));
        }
        out
    }

    pub(super) fn eval_try(&mut self, try_stmt: &TryStatement<'a>, state: FlowState) -> ExitStates {
        self.scopes.push(FxHashMap::default());
        let mut try_exits = self.eval_statements(&try_stmt.block.body, state);
        self.scopes.pop();
        let mut combined = if let Some(handler) = &try_stmt.handler {
            let catch_exits = try_exits
                .throw_exit
                .take()
                .map_or_else(ExitStates::default, |s| {
                    self.scopes.push(FxHashMap::default());
                    if let Some(p) = &handler.param {
                        self.bind_pattern(&p.pattern);
                    }
                    let c = self.eval_statements(&handler.body.body, s);
                    self.scopes.pop();
                    c
                });
            try_exits.join(catch_exits)
        } else {
            try_exits
        };
        let Some(finalizer) = &try_stmt.finalizer else {
            return combined;
        };
        let mut run = |incoming: Option<FlowState>| -> ExitStates {
            incoming.map_or_else(ExitStates::default, |s| {
                self.scopes.push(FxHashMap::default());
                let res = self.eval_statements(&finalizer.body, s);
                self.scopes.pop();
                res
            })
        };
        let mut out = run(combined.normal.take());
        for (is_throw, incoming) in [
            (false, combined.return_exit.take()),
            (true, combined.throw_exit.take()),
        ] {
            let mut r = run(incoming);
            let resumed = r.normal.take();
            if is_throw {
                out.throw_exit = FlowState::join(out.throw_exit, resumed);
            } else {
                out.return_exit = FlowState::join(out.return_exit, resumed);
            }
            out = out.join(r);
        }
        for (label, state) in std::mem::take(&mut combined.break_exits) {
            let mut r = run(Some(state));
            if let Some(resumed) = r.normal.take() {
                ExitStates::add_labeled(&mut out.break_exits, label, resumed);
            }
            out = out.join(r);
        }
        for (label, state) in std::mem::take(&mut combined.continue_exits) {
            let mut r = run(Some(state));
            if let Some(resumed) = r.normal.take() {
                ExitStates::add_labeled(&mut out.continue_exits, label, resumed);
            }
            out = out.join(r);
        }
        out
    }
}
