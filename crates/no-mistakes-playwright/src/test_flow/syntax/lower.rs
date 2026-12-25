use super::Syntax;
use crate::test_flow::{BindingTarget, LowerError, Value};
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, BindingPattern, CallExpression, Expression, Statement,
};
use oxc_span::GetSpan;
use std::sync::Arc;

const DESTRUCTURE_ERR: &str = "could not lower a destructuring declaration";

impl Syntax<'_, '_> {
    pub(super) fn err(&self, offset: u32, reason: &'static str) -> LowerError {
        LowerError {
            line: self.line(offset),
            reason,
        }
    }

    pub(super) fn binding_target(
        &self,
        pattern: &BindingPattern<'_>,
        line: u32,
    ) -> Result<BindingTarget, LowerError> {
        let fail = || LowerError {
            line,
            reason: DESTRUCTURE_ERR,
        };
        match pattern {
            BindingPattern::BindingIdentifier(id) => {
                let symbol = id.symbol_id.get().ok_or_else(fail)?;
                if self.semantic.scoping().symbol_is_mutated(symbol) {
                    return Err(LowerError {
                        line,
                        reason: "could not lower a mutable variable declaration",
                    });
                }
                Ok(BindingTarget::Name(symbol))
            }
            BindingPattern::ArrayPattern(array) if array.rest.is_none() => array
                .elements
                .iter()
                .map(|slot| match slot {
                    oxc_ast::ast::ArrayPatternElement::Elision(_) => Ok(None),
                    oxc_ast::ast::ArrayPatternElement::BindingIdentifier(id) => {
                        let symbol = id.symbol_id.get().ok_or_else(fail)?;
                        if self.semantic.scoping().symbol_is_mutated(symbol) {
                            return Err(LowerError {
                                line,
                                reason: "could not lower a mutable variable declaration",
                            });
                        }
                        Ok(Some(symbol))
                    }
                    _ => Err(fail()),
                })
                .collect::<Result<Vec<_>, _>>()
                .map(BindingTarget::Array),
            BindingPattern::ObjectPattern(object) if object.rest.is_none() => object
                .properties
                .iter()
                .map(|property| {
                    let name = property.key.static_name().ok_or_else(fail)?;
                    let key = name.as_str().ok_or_else(fail)?;
                    let BindingPattern::BindingIdentifier(id) = &property.value else {
                        return Err(fail());
                    };
                    let symbol = id.symbol_id.get().ok_or_else(fail)?;
                    if self.semantic.scoping().symbol_is_mutated(symbol) {
                        return Err(LowerError {
                            line,
                            reason: "could not lower a mutable variable declaration",
                        });
                    }
                    Ok((Arc::from(key), symbol))
                })
                .collect::<Result<Vec<_>, _>>()
                .map(BindingTarget::Object),
            _ => Err(fail()),
        }
    }

    pub(super) fn promise_all(
        &self,
        call: &CallExpression<'_>,
        awaited: bool,
    ) -> Option<Result<Value, LowerError>> {
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
            return None;
        };
        if member.optional || member.property.name != "all" {
            return None;
        }
        let Expression::Identifier(id) = member.object.get_inner_expression() else {
            return None;
        };
        if id.name != "Promise" || self.symbol(id).is_some() {
            return None;
        }
        let [Argument::ArrayExpression(array)] = call.arguments.as_slice() else {
            return None;
        };
        if array
            .elements
            .iter()
            .any(|el| matches!(el, ArrayExpressionElement::SpreadElement(_)))
        {
            return None;
        }
        let mut elements = Vec::with_capacity(array.elements.len());
        for element in &array.elements {
            let value = match element {
                ArrayExpressionElement::Elision(_) => Value::Other,
                ArrayExpressionElement::SpreadElement(_) => return None,
                _ => match element.as_expression() {
                    Some(expr) => match self.expression(expr.get_inner_expression(), awaited) {
                        Ok(val) => val,
                        Err(err) => return Some(Err(err)),
                    },
                    None => return None,
                },
            };
            elements.push(value);
        }
        Some(Ok(Value::PromiseAll(elements, awaited)))
    }

    pub(super) fn unsupported_statement_reason(statement: &Statement<'_>) -> &'static str {
        match statement {
            Statement::FunctionDeclaration(_) => "could not lower a function declaration",
            Statement::ClassDeclaration(_) => "could not lower a class declaration",
            Statement::BreakStatement(_) | Statement::ContinueStatement(_) => {
                "could not lower a break or continue statement"
            }
            Statement::BlockStatement(_) => "could not lower a block statement",
            Statement::LabeledStatement(_) => "could not lower a labeled statement",
            Statement::WithStatement(_) => "could not lower a with statement",
            Statement::DebuggerStatement(_) => "could not lower a debugger statement",
            _ => "could not lower a statement to supported forms",
        }
    }

    pub(super) fn unsupported_expression_reason(expression: &Expression<'_>) -> &'static str {
        match expression {
            Expression::ComputedMemberExpression(_) => {
                "could not lower a computed member expression"
            }
            Expression::StaticMemberExpression(member) if member.optional => {
                "could not lower an optional chaining expression"
            }
            Expression::CallExpression(call) if call.optional => {
                "could not lower an optional chaining expression"
            }
            Expression::ChainExpression(_) => "could not lower an optional chaining expression",
            Expression::AssignmentExpression(_) => "could not lower an assignment expression",
            Expression::ConditionalExpression(_) => "could not lower a conditional expression",
            Expression::BinaryExpression(_) => "could not lower a binary expression",
            Expression::LogicalExpression(_) => "could not lower a logical expression",
            Expression::UnaryExpression(_) => "could not lower a unary expression",
            Expression::UpdateExpression(_) => "could not lower an update expression",
            Expression::SequenceExpression(_) => "could not lower a sequence expression",
            Expression::TaggedTemplateExpression(_) => {
                "could not lower a tagged template expression"
            }
            Expression::TSAsExpression(_)
            | Expression::TSSatisfiesExpression(_)
            | Expression::TSTypeAssertion(_)
            | Expression::TSNonNullExpression(_) => "could not lower a TypeScript assertion",
            Expression::YieldExpression(_) => "could not lower a yield expression",
            Expression::ClassExpression(_) => "could not lower a class expression",
            _ => "could not lower an expression to supported forms",
        }
    }

    pub(super) fn lower_err_for_expr(&self, expression: &Expression<'_>) -> LowerError {
        self.err(
            expression.span().start,
            Self::unsupported_expression_reason(expression),
        )
    }
}
