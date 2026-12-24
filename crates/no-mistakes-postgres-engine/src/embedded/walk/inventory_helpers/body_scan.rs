//! One pass over a module for what a helper walker cannot see where it stands.

use crate::fx::FxHashSet;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BindingPattern, CallExpression, ChainElement, ConditionalExpression, DoWhileStatement,
    Expression, ExpressionStatement, ForStatement, IfStatement, Program, UnaryExpression,
    UnaryOperator, VariableDeclaration, VariableDeclarationKind, WhileStatement,
};
use oxc_ast_visit::{walk, Visit};

#[derive(Default)]
pub(super) struct ModuleScan {
    /// Spans of the calls whose result is dropped or only tested.
    pub(super) unused_results: FxHashSet<(u32, u32)>,
    /// Names a `const` initializes with text that can be SQL. Scopes are not
    /// told apart: a shadowed name only keeps an advisory.
    pub(super) sql_constants: FxHashSet<String>,
}

pub(super) fn scan(program: &Program<'_>) -> ModuleScan {
    let mut scan = ModuleScan::default();
    scan.visit_program(program);
    scan
}

impl ModuleScan {
    fn call(&mut self, call: &CallExpression<'_>) {
        self.unused_results.insert((call.span.start, call.span.end));
    }

    // Everything that only decides which way to go.
    fn condition(&mut self, expr: &Expression<'_>) {
        match unwrap_ts_wrappers(expr) {
            Expression::AwaitExpression(awaited) => self.condition(&awaited.argument),
            Expression::LogicalExpression(logical) => {
                self.condition(&logical.left);
                self.condition(&logical.right);
            }
            Expression::UnaryExpression(unary) => self.condition(&unary.argument),
            Expression::CallExpression(call) => self.call(call),
            Expression::ChainExpression(chain) => self.chain(&chain.expression),
            _ => {}
        }
    }

    // The value of a whole statement.
    fn dropped(&mut self, expr: &Expression<'_>) {
        match unwrap_ts_wrappers(expr) {
            Expression::AwaitExpression(awaited) => self.dropped(&awaited.argument),
            Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::Void => {
                self.dropped(&unary.argument);
            }
            Expression::LogicalExpression(logical)
                if logical.operator == oxc_ast::ast::LogicalOperator::And =>
            {
                self.condition(&logical.left);
                self.dropped(&logical.right);
            }
            Expression::ConditionalExpression(choice) => {
                self.dropped(&choice.consequent);
                self.dropped(&choice.alternate);
            }
            Expression::CallExpression(call) => self.call(call),
            Expression::ChainExpression(chain) => self.chain(&chain.expression),
            _ => {}
        }
    }

    fn chain(&mut self, element: &ChainElement<'_>) {
        if let ChainElement::CallExpression(call) = element {
            self.call(call);
        }
    }
}

impl<'a> Visit<'a> for ModuleScan {
    fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
        if decl.kind == VariableDeclarationKind::Const {
            for declarator in &decl.declarations {
                if let (BindingPattern::BindingIdentifier(id), Some(init)) =
                    (&declarator.id, &declarator.init)
                {
                    if super::sql_text::can_be_sql(init, &self.sql_constants) {
                        self.sql_constants.insert(id.name.to_string());
                    }
                }
            }
        }
        walk::walk_variable_declaration(self, decl);
    }

    fn visit_expression_statement(&mut self, stmt: &ExpressionStatement<'a>) {
        self.dropped(&stmt.expression);
        walk::walk_expression_statement(self, stmt);
    }

    fn visit_if_statement(&mut self, stmt: &IfStatement<'a>) {
        self.condition(&stmt.test);
        walk::walk_if_statement(self, stmt);
    }

    fn visit_while_statement(&mut self, stmt: &WhileStatement<'a>) {
        self.condition(&stmt.test);
        walk::walk_while_statement(self, stmt);
    }

    fn visit_do_while_statement(&mut self, stmt: &DoWhileStatement<'a>) {
        self.condition(&stmt.test);
        walk::walk_do_while_statement(self, stmt);
    }

    fn visit_for_statement(&mut self, stmt: &ForStatement<'a>) {
        if let Some(test) = &stmt.test {
            self.condition(test);
        }
        walk::walk_for_statement(self, stmt);
    }

    fn visit_conditional_expression(&mut self, expr: &ConditionalExpression<'a>) {
        self.condition(&expr.test);
        walk::walk_conditional_expression(self, expr);
    }

    fn visit_unary_expression(&mut self, expr: &UnaryExpression<'a>) {
        if matches!(
            expr.operator,
            UnaryOperator::LogicalNot | UnaryOperator::Typeof
        ) {
            self.condition(&expr.argument);
        }
        walk::walk_unary_expression(self, expr);
    }
}
