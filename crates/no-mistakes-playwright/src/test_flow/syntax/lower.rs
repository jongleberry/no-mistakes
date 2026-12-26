use super::Syntax;
use crate::test_flow::{BindingTarget, LowerError, Value};
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, BindingPattern, CallExpression, Expression, Statement,
};
use oxc_span::GetSpan;
use std::sync::Arc;
mod returns;
const DESTRUCTURE_ERR: &str = "could not lower a destructuring declaration";

impl Syntax<'_, '_> {
    pub(super) fn err(&self, offset: u32, reason: &'static str) -> LowerError {
        LowerError {
            line: self.line(offset),
            reason,
        }
    }

    fn immutable_symbol(
        &self,
        id: &oxc_ast::ast::BindingIdentifier<'_>,
        line: u32,
    ) -> Result<oxc_semantic::SymbolId, LowerError> {
        let symbol = id.symbol_id.get().ok_or(LowerError {
            line,
            reason: DESTRUCTURE_ERR,
        })?;
        if self.semantic.scoping().symbol_is_mutated(symbol) {
            return Err(LowerError {
                line,
                reason: "could not lower a mutable variable declaration",
            });
        }
        Ok(symbol)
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
                self.immutable_symbol(id, line).map(BindingTarget::Name)
            }
            BindingPattern::ArrayPattern(array) if array.rest.is_none() => array
                .elements
                .iter()
                .map(|slot| match slot {
                    oxc_ast::ast::ArrayPatternElement::Elision(_) => Ok(None),
                    oxc_ast::ast::ArrayPatternElement::BindingIdentifier(id) => {
                        self.immutable_symbol(id, line).map(Some)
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
                    Ok((Arc::from(key), self.immutable_symbol(id, line)?))
                })
                .collect::<Result<Vec<_>, _>>()
                .map(BindingTarget::Object),
            _ => Err(fail()),
        }
    }

    pub(super) fn lower_call(
        &self,
        call: &CallExpression<'_>,
        awaited: bool,
    ) -> Result<Value, LowerError> {
        if let Some(method) =
            super::callback::console_method(call, self.semantic).filter(|_| !awaited)
        {
            return self.logged_call(call, method);
        }
        let special = self.returned_binding(call);
        if let Some(value) = special.or_else(|| self.promise_all(call, awaited)) {
            return value;
        }
        let callee = Box::new(self.value(&call.callee)?);
        self.arguments(&call.arguments)
            .map(|args| Value::Call(callee, args, awaited))
    }

    pub(in crate::test_flow) fn is_promise_all(&self, call: &CallExpression<'_>) -> bool {
        matches!(call.callee.get_inner_expression(), Expression::StaticMemberExpression(member)
            if !member.optional && member.property.name == "all"
            && matches!(member.object.get_inner_expression(), Expression::Identifier(id)
                if id.name == "Promise" && super::callback::is_unshadowed_global(id, self.semantic)))
    }

    fn promise_all(
        &self,
        call: &CallExpression<'_>,
        awaited: bool,
    ) -> Option<Result<Value, LowerError>> {
        if !self.is_promise_all(call) {
            return None;
        }
        if super::super::containers::implicit::has_thenable(self, call) {
            let err = self.err(call.span.start, "could not follow thenable resolution");
            return Some(Err(err));
        }
        if let [Argument::Identifier(id)] = call.arguments.as_slice() {
            let symbol = self.symbol(id)?;
            if matches!(self.semantic.symbol_declaration(symbol).kind(), oxc_ast::AstKind::VariableDeclarator(decl)
                if matches!(decl.init.as_ref().map(Expression::get_inner_expression), Some(Expression::ArrayExpression(_))))
            {
                return Some(Ok(Value::Binding(symbol)));
            }
        }
        let [Argument::ArrayExpression(array)] = call.arguments.as_slice() else {
            return None;
        };
        let mut elements = Vec::with_capacity(array.elements.len());
        for element in &array.elements {
            let value = match element {
                ArrayExpressionElement::Elision(_) => Value::Other,
                ArrayExpressionElement::SpreadElement(_) => return None,
                _ => {
                    match self.expression(element.as_expression()?.get_inner_expression(), awaited)
                    {
                        Ok(val) => val,
                        Err(err) => return Some(Err(err)),
                    }
                }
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
            _ => "could not lower a statement to supported forms",
        }
    }

    pub(super) fn unsupported_expression_reason(expression: &Expression<'_>) -> &'static str {
        match expression {
            Expression::ComputedMemberExpression(_) => {
                "could not lower a computed member expression"
            }
            Expression::ChainExpression(_) => "could not lower an optional chaining expression",
            Expression::AssignmentExpression(_) => "could not lower an assignment expression",
            Expression::UnaryExpression(_) => "could not lower a unary expression",
            _ => "could not lower an expression to supported forms",
        }
    }

    pub(super) fn arguments(&self, arguments: &[Argument<'_>]) -> Result<Vec<Value>, LowerError> {
        self.lower_arguments(arguments, Self::value)
    }

    pub(super) fn lower_arguments(
        &self,
        arguments: &[Argument<'_>],
        lower: impl Fn(&Self, &Expression<'_>) -> Result<Value, LowerError>,
    ) -> Result<Vec<Value>, LowerError> {
        arguments
            .iter()
            .map(|arg| match arg {
                Argument::SpreadElement(spread) => {
                    Ok(Value::Spread(Box::new(lower(self, &spread.argument)?)))
                }
                _ => {
                    let expr = arg.as_expression().ok_or_else(|| {
                        self.err(arg.span().start, "could not lower a call argument")
                    })?;
                    lower(self, expr)
                }
            })
            .collect()
    }

    pub(super) fn lower_err_for_expr(&self, expression: &Expression<'_>) -> LowerError {
        self.err(
            expression.span().start,
            Self::unsupported_expression_reason(expression),
        )
    }
}
