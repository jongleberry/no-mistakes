//! Control-flow statement dispatch (blocks, if, loops, switch, labels, declarations).
use super::expr::{eval_after, eval_expr, eval_unknown_stmt};
use super::flow::{Analyzer, ExitStates, FlowState};
use crate::fx::FxHashMap;
use oxc_ast::ast::{Expression, ForStatement, ForStatementInit, ForStatementLeft, Statement};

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
            Statement::FunctionDeclaration(func) => self.eval_fn_decl(func, state),
            Statement::ClassDeclaration(class) => {
                self.eval_class_stmt(class.id.as_ref(), stmt, state)
            }
            Statement::ReturnStatement(ret) => self.eval_return(ret.argument.as_ref(), state),
            Statement::ThrowStatement(thr) => {
                let mut exits = eval_expr(self, &thr.argument, state);
                exits.throw_exit = FlowState::join(exits.throw_exit, exits.normal.take());
                exits
            }
            Statement::BreakStatement(brk) => {
                let mut out = ExitStates::default();
                ExitStates::add_labeled(
                    &mut out.break_exits,
                    brk.label.as_ref().map(|l| l.name.to_string()),
                    state,
                );
                out
            }
            Statement::ContinueStatement(cont) => {
                let mut out = ExitStates::default();
                ExitStates::add_labeled(
                    &mut out.continue_exits,
                    cont.label.as_ref().map(|l| l.name.to_string()),
                    state,
                );
                out
            }
            Statement::LabeledStatement(labeled) => {
                self.eval_labeled(labeled.label.name.as_str(), &labeled.body, state)
            }
            Statement::IfStatement(if_stmt) => self.eval_if(if_stmt, state),
            Statement::TryStatement(try_stmt) => self.eval_try(try_stmt, state),
            Statement::ForOfStatement(f) => {
                self.eval_for_each(&f.left, &f.right, &f.body, None, state)
            }
            Statement::ForInStatement(f) => {
                self.eval_for_each(&f.left, &f.right, &f.body, None, state)
            }
            Statement::ForStatement(f) => self.eval_for_stmt(f, None, state),
            Statement::WhileStatement(w) => {
                self.eval_loop(Some(&w.test), &w.body, None, false, None, state)
            }
            Statement::DoWhileStatement(dw) => {
                self.eval_loop(Some(&dw.test), &dw.body, None, true, None, state)
            }
            Statement::SwitchStatement(sw) => self.eval_switch(sw, state),
            Statement::ExportDeclaration(_) | Statement::ExportDefaultDeclaration(_) => {
                self.eval_export_stmt(stmt, state)
            }
            Statement::EmptyStatement(_)
            | Statement::DebuggerStatement(_)
            | Statement::ImportDeclaration(_)
            | Statement::ExportNamedDeclaration(_)
            | Statement::ExportAllDeclaration(_)
            | Statement::TSTypeAliasDeclaration(_)
            | Statement::TSInterfaceDeclaration(_)
            | Statement::TSEnumDeclaration(_) => ExitStates::normal_only(state),
            other => eval_unknown_stmt(self, other, state),
        }
    }

    fn eval_labeled(&mut self, label: &str, body: &Statement<'a>, state: FlowState) -> ExitStates {
        match body {
            Statement::ForOfStatement(f) => {
                self.eval_for_each(&f.left, &f.right, &f.body, Some(label), state)
            }
            Statement::ForInStatement(f) => {
                self.eval_for_each(&f.left, &f.right, &f.body, Some(label), state)
            }
            Statement::ForStatement(f) => self.eval_for_stmt(f, Some(label), state),
            Statement::WhileStatement(w) => {
                self.eval_loop(Some(&w.test), &w.body, None, false, Some(label), state)
            }
            Statement::DoWhileStatement(dw) => {
                self.eval_loop(Some(&dw.test), &dw.body, None, true, Some(label), state)
            }
            other => {
                let mut exits = self.eval_statement(other, state);
                let broken = exits.take_break(Some(label));
                exits.normal = FlowState::join(exits.normal, broken);
                exits
            }
        }
    }

    fn eval_return(&mut self, arg: Option<&Expression<'a>>, state: FlowState) -> ExitStates {
        let mut exits = match arg {
            Some(expr) => eval_expr(self, expr, state),
            None => ExitStates::normal_only(state),
        };
        exits.return_exit = FlowState::join(exits.return_exit, exits.normal.take());
        exits
    }

    fn eval_if(&mut self, if_stmt: &oxc_ast::ast::IfStatement<'a>, state: FlowState) -> ExitStates {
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

    fn eval_for_each(
        &mut self,
        left: &ForStatementLeft<'a>,
        right: &Expression<'a>,
        body: &Statement<'a>,
        label: Option<&str>,
        state: FlowState,
    ) -> ExitStates {
        self.scopes.push(FxHashMap::default());
        let exits = eval_expr(self, right, state);
        if let ForStatementLeft::VariableDeclaration(decl) = left {
            for d in &decl.declarations {
                self.bind_pattern(&d.id);
            }
        }
        let out = eval_after(exits, |s| self.eval_loop(None, body, None, false, label, s));
        self.scopes.pop();
        out
    }

    fn eval_for_stmt(
        &mut self,
        f: &ForStatement<'a>,
        label: Option<&str>,
        state: FlowState,
    ) -> ExitStates {
        self.scopes.push(FxHashMap::default());
        let init = match &f.init {
            Some(ForStatementInit::VariableDeclaration(d)) => self.eval_var_decl(d, state),
            Some(init) => {
                if let Some(e) = init.as_expression() {
                    eval_expr(self, e, state)
                } else {
                    ExitStates::normal_only(state)
                }
            }
            None => ExitStates::normal_only(state),
        };
        let out = eval_after(init, |s| {
            self.eval_loop(f.test.as_ref(), &f.body, f.update.as_ref(), false, label, s)
        });
        self.scopes.pop();
        out
    }
}
