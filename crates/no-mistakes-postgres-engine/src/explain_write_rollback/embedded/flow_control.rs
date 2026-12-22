//! Control-flow statement dispatch (if, try/catch/finally, declarations).
use super::expr::eval_expr;
use super::flow::{Analyzer, ExitStates, FlowState};
use crate::fx::FxHashMap;
use oxc_ast::ast::{Declaration, ExportDefaultDeclarationKind, Statement};

impl<'a> Analyzer<'a> {
    pub(super) fn eval_statement(&mut self, stmt: &Statement<'a>, state: FlowState) -> ExitStates {
        match stmt {
            Statement::BlockStatement(block) => {
                self.scopes.push(FxHashMap::default());
                let exits = self.eval_statements(&block.body, state);
                self.scopes.pop();
                exits
            }
            Statement::ExpressionStatement(e) => eval_expr(self, &e.expression, state),
            Statement::VariableDeclaration(decl) => self.eval_var_decl(decl, state),
            Statement::ReturnStatement(ret) => {
                let mut exits = match &ret.argument {
                    Some(arg) => eval_expr(self, arg, state),
                    None => ExitStates::normal_only(state),
                };
                exits.return_exit = FlowState::join(exits.return_exit, exits.normal.take());
                exits
            }
            Statement::ThrowStatement(thr) => {
                let mut exits = eval_expr(self, &thr.argument, state);
                exits.throw_exit = FlowState::join(exits.throw_exit, exits.normal.take());
                exits
            }
            Statement::BreakStatement(_) => ExitStates {
                break_exit: Some(state),
                ..ExitStates::default()
            },
            Statement::ContinueStatement(_) => ExitStates {
                continue_exit: Some(state),
                ..ExitStates::default()
            },
            Statement::IfStatement(if_stmt) => {
                let mut test = eval_expr(self, &if_stmt.test, state);
                let Some(after) = test.normal.take() else {
                    return test;
                };
                let cons = self.eval_statement(&if_stmt.consequent, after.clone());
                let alt = match &if_stmt.alternate {
                    Some(a) => self.eval_statement(a, after),
                    None => ExitStates::normal_only(after),
                };
                test.join(cons).join(alt)
            }
            Statement::TryStatement(try_stmt) => self.eval_try(try_stmt, state),
            Statement::FunctionDeclaration(func) => {
                if let Some(id) = &func.id {
                    self.alloc_binding(id.name.as_str());
                }
                self.eval_function_decl(func);
                ExitStates::normal_only(state)
            }
            Statement::ExportDeclaration(exp) => self.eval_declaration(&exp.declaration, state),
            Statement::ExportDefaultDeclaration(exp) => match &exp.declaration {
                ExportDefaultDeclarationKind::FunctionDeclaration(func) => {
                    self.eval_function_decl(func);
                    ExitStates::normal_only(state)
                }
                other => match other.as_expression() {
                    Some(e) => eval_expr(self, e, state),
                    None => ExitStates::normal_only(state),
                },
            },
            Statement::WhileStatement(_)
            | Statement::DoWhileStatement(_)
            | Statement::ForStatement(_)
            | Statement::ForOfStatement(_)
            | Statement::ForInStatement(_)
            | Statement::SwitchStatement(_) => self.eval_loop_or_switch(stmt, state),
            _ => ExitStates::normal_only(state),
        }
    }

    fn eval_declaration(&mut self, decl: &Declaration<'a>, state: FlowState) -> ExitStates {
        match decl {
            Declaration::FunctionDeclaration(func) => {
                if let Some(id) = &func.id {
                    self.alloc_binding(id.name.as_str());
                }
                self.eval_function_decl(func);
                ExitStates::normal_only(state)
            }
            Declaration::VariableDeclaration(var_decl) => self.eval_var_decl(var_decl, state),
            _ => ExitStates::normal_only(state),
        }
    }

    fn eval_try(
        &mut self,
        try_stmt: &oxc_ast::ast::TryStatement<'a>,
        state: FlowState,
    ) -> ExitStates {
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
        let run = |this: &mut Self, incoming: Option<FlowState>| -> ExitStates {
            incoming.map_or_else(ExitStates::default, |s| {
                this.scopes.push(FxHashMap::default());
                let res = this.eval_statements(&finalizer.body, s);
                this.scopes.pop();
                res
            })
        };
        let norm = run(self, combined.normal.take());
        let ret = run(self, combined.return_exit.take());
        let thr = run(self, combined.throw_exit.take());
        let brk = run(self, combined.break_exit.take());
        let cont = run(self, combined.continue_exit.take());
        ExitStates {
            normal: norm.normal,
            return_exit: FlowState::join(
                norm.return_exit,
                FlowState::join(ret.normal, ret.return_exit),
            ),
            throw_exit: [
                norm.throw_exit,
                ret.throw_exit,
                thr.normal,
                thr.throw_exit,
                brk.throw_exit,
                cont.throw_exit,
            ]
            .into_iter()
            .fold(None, FlowState::join),
            break_exit: FlowState::join(
                norm.break_exit,
                FlowState::join(brk.normal, brk.break_exit),
            ),
            continue_exit: FlowState::join(
                norm.continue_exit,
                FlowState::join(cont.normal, cont.continue_exit),
            ),
        }
    }
}
