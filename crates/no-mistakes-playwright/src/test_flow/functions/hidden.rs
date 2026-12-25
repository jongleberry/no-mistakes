use super::UNSUPPORTED;
use crate::test_flow::syntax::Syntax;
use oxc_ast::ast::{
    AssignmentPattern, CallExpression, Function, FunctionType, IdentifierReference, Statement,
    ThrowStatement,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::ScopeFlags;

/// Refuses a body whose lowering would leave out code that can run: a hoisted
/// declaration after a `return`, a pattern default that makes a call, a
/// thrown expression that makes a call and cannot be lowered, or `arguments`.
pub(super) fn reject_hidden_code<'ast>(
    syntax: &Syntax<'_, 'ast>,
    statements: &[Statement<'ast>],
) -> Result<(), &'static str> {
    let mut hidden = Hidden {
        syntax,
        found: false,
    };
    for statement in statements {
        hidden.visit_statement(statement);
    }
    (!hidden.found).then_some(()).ok_or(UNSUPPORTED)
}

struct Hidden<'a, 'b, 'ast> {
    syntax: &'a Syntax<'b, 'ast>,
    found: bool,
}

impl<'ast> Visit<'ast> for Hidden<'_, '_, 'ast> {
    fn visit_function(&mut self, function: &Function<'ast>, flags: ScopeFlags) {
        self.found |= function.r#type == FunctionType::FunctionDeclaration;
        walk::walk_function(self, function, flags);
    }

    fn visit_assignment_pattern(&mut self, pattern: &AssignmentPattern<'ast>) {
        let mut calls = Calls(false);
        calls.visit_expression(&pattern.right);
        self.found |= calls.0;
        walk::walk_assignment_pattern(self, pattern);
    }

    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'ast>) {
        self.found |= id.name == "arguments";
    }

    fn visit_throw_statement(&mut self, statement: &ThrowStatement<'ast>) {
        if self.syntax.value(&statement.argument).is_err() {
            let mut calls = Calls(false);
            calls.visit_expression(&statement.argument);
            self.found |= calls.0;
        }
        walk::walk_throw_statement(self, statement);
    }
}

struct Calls(bool);

impl<'ast> Visit<'ast> for Calls {
    fn visit_call_expression(&mut self, _: &CallExpression<'ast>) {
        self.0 = true;
    }
}
