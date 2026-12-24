//! Whether an expression can be SQL text, judged by its shape.
//!
//! A library function is trusted with its own SQL, not with SQL its caller
//! passes. A shape not listed here can be SQL.

use super::super::{transaction_flow::scoped_transaction, ScopeVisitor};
use super::sql_class::class_key;
use super::sql_concat::concatenation;
use super::sql_summary::SqlSummary;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, BinaryOperator, CallExpression, ChainElement, Expression, ObjectMethodKind,
    ObjectPropertyKind,
};

/// The joined summary of every argument of a call.
pub(super) fn summarize_arguments(call: &CallExpression<'_>) -> SqlSummary {
    let mut out = SqlSummary::default();
    for argument in &call.arguments {
        match argument {
            Argument::SpreadElement(spread) => summarize(&spread.argument, &mut out),
            _ => {
                if let Some(expr) = argument.as_expression() {
                    summarize(expr, &mut out);
                }
            }
        }
    }
    out
}

impl ScopeVisitor<'_> {
    /// What a call passes besides executors.
    pub(super) fn passed_sql(&self, call: &CallExpression<'_>) -> SqlSummary {
        let passed = summarize_arguments(call);
        self.inventory_helpers
            .sql_names
            .open(&passed, |name| match self.binding(name) {
                Some(binding) => {
                    binding.executor_alias == Some(true)
                        || scoped_transaction(self, name, call.span.start).is_some()
                }
                None => self.bindings.contains(name),
            })
    }
}

pub(super) fn summarize(expr: &Expression<'_>, out: &mut SqlSummary) {
    match unwrap_ts_wrappers(expr) {
        Expression::NumericLiteral(_)
        | Expression::BigIntLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NullLiteral(_)
        | Expression::RegExpLiteral(_)
        | Expression::UnaryExpression(_)
        | Expression::UpdateExpression(_)
        | Expression::ArrowFunctionExpression(_)
        | Expression::FunctionExpression(_) => {}
        // Passed itself it is no SQL; a property read finds its statics.
        Expression::ClassExpression(class) => {
            out.names.insert((class_key(class), None));
        }
        // A single word, such as a savepoint label, is no statement.
        Expression::StringLiteral(text) => {
            out.possible |= text
                .value
                .as_str()
                .is_none_or(|text| text.trim().contains(char::is_whitespace));
        }
        Expression::TemplateLiteral(_) => concatenation(expr, out),
        Expression::BinaryExpression(sum) => {
            if sum.operator == BinaryOperator::Addition {
                concatenation(expr, out);
            }
        }
        Expression::ConditionalExpression(choice) => {
            summarize(&choice.consequent, out);
            summarize(&choice.alternate, out);
        }
        Expression::LogicalExpression(choice) => {
            summarize(&choice.left, out);
            summarize(&choice.right, out);
        }
        Expression::SequenceExpression(sequence) => {
            if let Some(last) = sequence.expressions.last() {
                summarize(last, out);
            }
        }
        Expression::AssignmentExpression(assignment) => summarize(&assignment.right, out),
        Expression::AwaitExpression(awaited) => summarize(&awaited.argument, out),
        Expression::ArrayExpression(array) => {
            for element in &array.elements {
                if let oxc_ast::ast::ArrayExpressionElement::SpreadElement(spread) = element {
                    summarize(&spread.argument, out);
                } else if let Some(expr) = element.as_expression() {
                    summarize(expr, out);
                }
            }
        }
        Expression::ObjectExpression(object) => {
            for property in &object.properties {
                match property {
                    // A copy carries what a property read of the source gives.
                    ObjectPropertyKind::SpreadProperty(spread) => {
                        read_of(&spread.argument, "", out);
                    }
                    ObjectPropertyKind::ObjectProperty(p) => summarize(&p.value, out),
                    ObjectPropertyKind::MethodProperty(method) => {
                        out.possible |= method.kind == ObjectMethodKind::Get;
                    }
                }
            }
        }
        Expression::Identifier(id) => {
            out.names.insert((id.name.to_string(), None));
        }
        Expression::ChainExpression(chain) => match &chain.expression {
            ChainElement::TSNonNullExpression(inner) => summarize(&inner.expression, out),
            element => match element.as_member_expression() {
                Some(member) => member_of(
                    member.object(),
                    member.static_property_name().and_then(|n| n.as_str()),
                    out,
                ),
                None => out.possible = true,
            },
        },
        other => match other.as_member_expression() {
            Some(member) => member_of(
                member.object(),
                member.static_property_name().and_then(|n| n.as_str()),
                out,
            ),
            None => out.possible = true,
        },
    }
}

/// A property is judged by the object it is read from.
fn member_of(object: &Expression<'_>, property: Option<&str>, out: &mut SqlSummary) {
    let object = unwrap_ts_wrappers(object);
    match object.as_member_expression() {
        Some(member) => member_of(
            member.object(),
            member.static_property_name().and_then(|n| n.as_str()),
            out,
        ),
        // A property with no fixed name is still a property.
        None => read_of(object, property.unwrap_or_default(), out),
    }
}

fn read_of(object: &Expression<'_>, property: &str, out: &mut SqlSummary) {
    let mut read = SqlSummary::default();
    summarize(object, &mut read);
    read.read_property(property);
    out.join(&read);
}
