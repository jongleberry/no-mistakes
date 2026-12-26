//! A local assignment is just storage if every read only compares identity.
//! Reject other uses even in closures and before the assignment. A shadow with
//! the same spelling can only prevent the proof.
use super::body::BodyWalker;
use super::body_alias::resolve_tracked_expr;
use crate::fx::FxHashSet;
use oxc_ast::ast::{
    AssignmentOperator, AssignmentTarget, BinaryExpression, BinaryOperator, BindingPattern,
    ChainElement, Expression, FunctionBody, IdentifierReference, LogicalOperator, Statement,
    VariableDeclarationKind,
};
use oxc_ast_visit::Visit;

#[derive(Default)]
pub(super) struct Stores {
    harmless: FxHashSet<u32>,
    other: FxHashSet<String>,
    candidates: Vec<(String, (u32, u32))>,
}

impl Stores {
    pub(super) fn body(&mut self, body: &FunctionBody<'_>) {
        let mut locals = FxHashSet::default();
        for statement in &body.statements {
            match statement {
                Statement::VariableDeclaration(decl)
                    if decl.kind == VariableDeclarationKind::Let =>
                {
                    for var in &decl.declarations {
                        if let BindingPattern::BindingIdentifier(id) = &var.id {
                            locals.insert(id.name.as_str());
                        }
                    }
                }
                Statement::ExpressionStatement(stmt) => {
                    let Expression::AssignmentExpression(assign) = &stmt.expression else {
                        continue;
                    };
                    let AssignmentTarget::AssignmentTargetIdentifier(target) = &assign.left else {
                        continue;
                    };
                    if assign.operator == AssignmentOperator::Assign
                        && locals.contains(target.name.as_str())
                        && matches!(assign.right, Expression::Identifier(_))
                    {
                        self.harmless.insert(target.span.start);
                        self.candidates.push((
                            target.name.to_string(),
                            (assign.span.start, assign.span.end),
                        ));
                    }
                }
                _ => {}
            }
        }
    }

    pub(super) fn comparison(&mut self, expr: &BinaryExpression<'_>) {
        if matches!(
            expr.operator,
            BinaryOperator::StrictEquality | BinaryOperator::StrictInequality
        ) {
            for operand in [&expr.left, &expr.right] {
                if let Expression::Identifier(id) = operand {
                    self.harmless.insert(id.span.start);
                }
            }
        }
    }

    pub(super) fn reference(&mut self, id: &IdentifierReference<'_>) {
        if !self.harmless.contains(&id.span.start) {
            self.other.insert(id.name.to_string());
        }
    }

    pub(super) fn proven(self) -> impl Iterator<Item = (u32, u32)> {
        self.candidates
            .into_iter()
            .filter_map(move |(name, span)| (!self.other.contains(&name)).then_some(span))
    }
}

impl<'a> BodyWalker<'a, '_> {
    // Visit the opaque call once and keep following the original transaction
    // through the fallback. Never treat the callback itself as an identity.
    pub(super) fn bind_fallback(&mut self, name: &str, init: &Expression<'a>) -> bool {
        let Expression::LogicalExpression(choice) = init else {
            return false;
        };
        let Expression::ChainExpression(chain) = &choice.left else {
            return false;
        };
        let ChainElement::CallExpression(call) = &chain.expression else {
            return false;
        };
        let Expression::Identifier(right) = &choice.right else {
            return false;
        };
        let passed = call.arguments.iter().any(|arg| {
            matches!(arg.as_expression(), Some(Expression::Identifier(id)) if id.name == right.name)
        });
        if choice.operator != LogicalOperator::Coalesce || !call.optional || !passed {
            return false;
        }
        let Some(binding) = resolve_tracked_expr(self, &choice.right) else {
            return false;
        };
        self.visit_expression(&choice.left);
        self.bind_in_scope(name.to_owned(), super::body::ScopeBinding::Tracked(binding));
        true
    }
}

pub(super) fn comparison(expr: &BinaryExpression<'_>) -> bool {
    expr.operator == BinaryOperator::In
        || (expr.operator.is_equality()
            && (expr.left.is_null_or_undefined() || expr.right.is_null_or_undefined()))
        || (matches!(
            expr.operator,
            BinaryOperator::StrictEquality | BinaryOperator::StrictInequality
        ) && matches!(expr.left, Expression::Identifier(_))
            && matches!(expr.right, Expression::Identifier(_)))
}
