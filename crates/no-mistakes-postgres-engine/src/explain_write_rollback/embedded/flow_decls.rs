//! Declaration and export statement evaluation for embedded rollback tracking.
use super::expr::{eval_expr, eval_unknown_stmt};
use super::flow::{Analyzer, ExitStates, FlowState};
use super::helpers::eval_function;
use oxc_ast::ast::{
    BindingIdentifier, Declaration, ExportDefaultDeclarationKind, Function, Statement,
};

impl<'a> Analyzer<'a> {
    pub(super) fn eval_export_stmt(
        &mut self,
        stmt: &Statement<'a>,
        state: FlowState,
    ) -> ExitStates {
        match stmt {
            Statement::ExportDeclaration(exp) => match &exp.declaration {
                Declaration::FunctionDeclaration(func) => self.eval_fn_decl(func, state),
                Declaration::VariableDeclaration(var_decl) => self.eval_var_decl(var_decl, state),
                Declaration::ClassDeclaration(class) => {
                    self.eval_class_stmt(class.id.as_ref(), stmt, state)
                }
                _ => ExitStates::normal_only(state),
            },
            Statement::ExportDefaultDeclaration(exp) => match &exp.declaration {
                ExportDefaultDeclarationKind::FunctionDeclaration(func) => {
                    self.eval_fn_decl(func, state)
                }
                ExportDefaultDeclarationKind::ClassDeclaration(_) => {
                    eval_unknown_stmt(self, stmt, state)
                }
                other => {
                    if let Some(e) = other.as_expression() {
                        eval_expr(self, e, state)
                    } else {
                        eval_unknown_stmt(self, stmt, state)
                    }
                }
            },
            _ => ExitStates::normal_only(state),
        }
    }

    pub(super) fn eval_class_stmt(
        &mut self,
        id: Option<&BindingIdentifier<'a>>,
        stmt: &Statement<'a>,
        state: FlowState,
    ) -> ExitStates {
        if let Some(id) = id {
            self.alloc_binding(id.name.as_str());
        }
        eval_unknown_stmt(self, stmt, state)
    }

    pub(super) fn eval_fn_decl(&mut self, func: &Function<'a>, state: FlowState) -> ExitStates {
        if let Some(id) = &func.id {
            self.alloc_binding(id.name.as_str());
        }
        eval_function(self, func, None);
        ExitStates::normal_only(state)
    }
}
