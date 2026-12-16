use crate::fx::FxHashSet;
use oxc_ast::ast::{
    Expression, IdentifierReference, Statement, UnaryExpression, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::operator::UnaryOperator;

/// Only a direct immutable binding with no possible consumer proves detachment.
/// Include references in closures and treat shadowed names as ambiguous.
#[derive(Default)]
pub(super) struct Uses<'a> {
    candidates: Vec<(&'a str, u32)>,
    references: FxHashSet<&'a str>,
}

impl<'a> Uses<'a> {
    pub(super) fn candidate(&mut self, item: &VariableDeclarator<'a>) {
        if let (Some(id), Some(Expression::CallExpression(call))) =
            (item.id.get_binding_identifier(), item.init.as_ref())
        {
            self.candidates.push((id.name.as_str(), call.span.start));
        }
    }

    pub(super) fn collect(mut self, statements: &[Statement<'a>], detached: &mut FxHashSet<u32>) {
        if self.candidates.is_empty() {
            return;
        }
        for stmt in statements {
            self.visit_statement(stmt);
        }
        if !self.references.contains("eval") {
            for (name, offset) in self.candidates {
                if !self.references.contains(name) {
                    detached.insert(offset);
                }
            }
        }
    }
}

impl<'a> Visit<'a> for Uses<'a> {
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        self.references.insert(id.name.as_str());
    }

    fn visit_unary_expression(&mut self, expr: &UnaryExpression<'a>) {
        // Discarding catch's result cannot join the request. Its arguments
        // can still capture or forward the original promise.
        if let (UnaryOperator::Void, Expression::CallExpression(call)) =
            (expr.operator, &expr.argument)
        {
            if matches!(&call.callee, Expression::StaticMemberExpression(member)
                if member.property.name == "catch" && matches!(member.object, Expression::Identifier(_)))
            {
                self.visit_arguments(&call.arguments);
                return;
            }
        }
        walk::walk_unary_expression(self, expr);
    }
}
