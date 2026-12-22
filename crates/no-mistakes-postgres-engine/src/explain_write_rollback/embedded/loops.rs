//! Loop and switch control-flow evaluation for embedded EXPLAIN rollback tracking.
use super::expr::eval_expr;
use super::flow::{Analyzer, ExitStates, FlowState};
use crate::fx::FxHashMap;
use oxc_ast::ast::{Expression, ForStatementInit, ForStatementLeft, Statement};

impl<'a> Analyzer<'a> {
    pub(super) fn eval_loop_or_switch(
        &mut self,
        stmt: &Statement<'a>,
        state: FlowState,
    ) -> ExitStates {
        match stmt {
            Statement::WhileStatement(w) => {
                let head = eval_expr(self, &w.test, state);
                self.eval_zero_or_more(head, &w.body)
            }
            Statement::DoWhileStatement(dw) => {
                let mut body = self.eval_statement(&dw.body, state);
                let mut after = FlowState::join(body.normal.take(), body.continue_exit.take());
                if let Some(s) = after.take() {
                    let test = eval_expr(self, &dw.test, s);
                    after = test.normal;
                    body.return_exit = FlowState::join(body.return_exit, test.return_exit);
                    body.throw_exit = FlowState::join(body.throw_exit, test.throw_exit);
                }
                body.normal = FlowState::join(after, body.break_exit.take());
                body
            }
            Statement::ForStatement(f) => {
                self.scopes.push(FxHashMap::default());
                let head = match &f.init {
                    Some(ForStatementInit::VariableDeclaration(d)) => self.eval_var_decl(d, state),
                    Some(init) => match init.as_expression() {
                        Some(e) => eval_expr(self, e, state),
                        None => ExitStates::normal_only(state),
                    },
                    None => ExitStates::normal_only(state),
                };
                let exits = self.eval_zero_or_more(head, &f.body);
                self.scopes.pop();
                exits
            }
            Statement::ForOfStatement(f) => self.eval_for_in_of(&f.right, &f.left, &f.body, state),
            Statement::ForInStatement(f) => self.eval_for_in_of(&f.right, &f.left, &f.body, state),
            Statement::SwitchStatement(sw) => {
                let mut exits = eval_expr(self, &sw.discriminant, state);
                let Some(cur) = exits.normal.take() else {
                    return exits;
                };
                let mut out = ExitStates::default();
                let mut has_default = false;
                for case in &sw.cases {
                    has_default |= case.test.is_none();
                    let mut c = self.eval_statements(&case.consequent, cur.clone());
                    out.normal = FlowState::join(
                        out.normal,
                        FlowState::join(c.normal.take(), c.break_exit.take()),
                    );
                    out.return_exit = FlowState::join(out.return_exit, c.return_exit);
                    out.throw_exit = FlowState::join(out.throw_exit, c.throw_exit);
                    out.continue_exit = FlowState::join(out.continue_exit, c.continue_exit);
                }
                if !has_default {
                    out.normal = FlowState::join(out.normal, Some(cur));
                }
                exits.join(out)
            }
            _ => ExitStates::normal_only(state),
        }
    }

    fn eval_for_in_of(
        &mut self,
        right: &Expression<'a>,
        left: &ForStatementLeft<'a>,
        body: &Statement<'a>,
        state: FlowState,
    ) -> ExitStates {
        let head = eval_expr(self, right, state);
        self.scopes.push(FxHashMap::default());
        if let ForStatementLeft::VariableDeclaration(d) = left {
            for decl in &d.declarations {
                self.bind_pattern(&decl.id);
            }
        }
        let exits = self.eval_zero_or_more(head, body);
        self.scopes.pop();
        exits
    }

    fn eval_zero_or_more(&mut self, mut head: ExitStates, body: &Statement<'a>) -> ExitStates {
        let Some(cur) = head.normal.take() else {
            return head;
        };
        let mut ran = self.eval_statement(body, cur.clone());
        let after = FlowState::join(
            Some(cur),
            FlowState::join(ran.normal.take(), ran.break_exit.take()),
        );
        head.normal = FlowState::join(after, ran.continue_exit.take());
        head.return_exit = FlowState::join(head.return_exit, ran.return_exit);
        head.throw_exit = FlowState::join(head.throw_exit, ran.throw_exit);
        head
    }
}
