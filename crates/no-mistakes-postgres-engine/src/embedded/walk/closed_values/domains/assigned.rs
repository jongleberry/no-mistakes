//! Every name written anywhere in the file, whatever scope it is declared in.
//! A guarded find proves its key equals the found row's field only while
//! nothing assigns the key, and a shadowing parameter counts too.
use super::unwrap_ts_wrappers;
use crate::embedded::walk::resolve::functions::reassigned::for_each_assigned_name;
use crate::fx::FxHashSet;
use oxc_ast::ast::{
    AssignmentExpression, Expression, ForInStatement, ForOfStatement, ForStatementLeft, Program,
    SimpleAssignmentTarget, UpdateExpression, VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast_visit::{walk, Visit};

#[derive(Default)]
pub(super) struct Assigned(pub FxHashSet<String>);

impl Assigned {
    pub(super) fn collect(program: &Program<'_>) -> FxHashSet<String> {
        let mut assigned = Self::default();
        assigned.visit_program(program);
        assigned.0
    }
}

impl<'a> Visit<'a> for Assigned {
    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        for_each_assigned_name(&assign.left, &mut |name| {
            self.0.insert(name.to_owned());
        });
        walk::walk_assignment_expression(self, assign);
    }
    // `var` may be declared twice in one function, so an initializer writes the
    // same binding. `let` and `const` cannot repeat, so they only shadow.
    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        if declaration.kind == VariableDeclarationKind::Var {
            for declarator in declaration.declarations.iter().filter(|d| d.init.is_some()) {
                crate::embedded::walk::resolve::for_each_bound_name(&declarator.id, &mut |name| {
                    self.0.insert(name.to_owned());
                });
            }
        }
        walk::walk_variable_declaration(self, declaration);
    }
    fn visit_update_expression(&mut self, update: &UpdateExpression<'a>) {
        match &update.argument {
            SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => {
                self.0.insert(id.name.to_string());
            }
            target => {
                if let Some(Expression::Identifier(id)) =
                    target.get_expression().map(unwrap_ts_wrappers)
                {
                    self.0.insert(id.name.to_string());
                }
            }
        }
        walk::walk_update_expression(self, update);
    }
    fn visit_for_of_statement(&mut self, statement: &ForOfStatement<'a>) {
        self.loop_target(&statement.left);
        walk::walk_for_of_statement(self, statement);
    }
    fn visit_for_in_statement(&mut self, statement: &ForInStatement<'a>) {
        self.loop_target(&statement.left);
        walk::walk_for_in_statement(self, statement);
    }
}

impl Assigned {
    fn loop_target(&mut self, left: &ForStatementLeft<'_>) {
        if let ForStatementLeft::VariableDeclaration(declaration) = left {
            if declaration.kind == VariableDeclarationKind::Var {
                for declarator in &declaration.declarations {
                    crate::embedded::walk::resolve::for_each_bound_name(
                        &declarator.id,
                        &mut |name| {
                            self.0.insert(name.to_owned());
                        },
                    );
                }
            }
        }
        if let Some(target) = left.as_assignment_target() {
            for_each_assigned_name(target, &mut |name| {
                self.0.insert(name.to_owned());
            });
        }
    }
}
