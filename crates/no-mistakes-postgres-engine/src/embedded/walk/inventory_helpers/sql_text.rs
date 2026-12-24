//! Whether an expression can be SQL text, judged by its shape.
//!
//! A library function is trusted with its own SQL, not with SQL its caller
//! passes. A shape not listed here can be SQL.

use super::super::{transaction_flow::scoped_transaction, ScopeVisitor};
use super::library_sql_text::is_written_label;
use super::sql_class::class_key;
use super::sql_concat::concatenation;
use super::sql_summary::SqlSummary;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, ArrayExpression, ArrayExpressionElement, BinaryOperator, CallExpression,
    ChainElement, Expression, MemberExpression, ObjectExpression, ObjectMethodKind,
    ObjectPropertyKind, StringLiteral,
};

/// The joined summary of every argument of a call. A library function takes its
/// SQL first, so a label written there is left out.
pub(super) fn summarize_arguments(call: &CallExpression<'_>, library: bool) -> SqlSummary {
    let mut out = SqlSummary::default();
    let label = library
        && call
            .arguments
            .first()
            .and_then(Argument::as_expression)
            .is_some_and(is_written_label);
    for argument in call.arguments.iter().skip(usize::from(label)) {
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
        let library = matches!(
            unwrap_ts_wrappers(&call.callee),
            Expression::Identifier(id)
                if self.inventory_helpers.library.contains(id.name.as_str())
                    && self.binding(id.name.as_str()).is_none()
        );
        let passed = summarize_arguments(call, library);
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
        quiet if never_text(quiet) => {}
        // Passed itself it is no SQL; a property read finds its statics.
        Expression::ClassExpression(class) => {
            out.names.insert((class_key(class), None));
        }
        Expression::StringLiteral(text) => out.possible |= can_be_statement(text),
        Expression::TemplateLiteral(_) | Expression::BinaryExpression(_) => {
            concatenation(expr, out);
        }
        Expression::ConditionalExpression(choice) => {
            either(&choice.consequent, &choice.alternate, out);
        }
        Expression::LogicalExpression(choice) => either(&choice.left, &choice.right, out),
        Expression::SequenceExpression(sequence) => {
            if let Some(last) = sequence.expressions.last() {
                summarize(last, out);
            }
        }
        Expression::AssignmentExpression(assignment) => summarize(&assignment.right, out),
        Expression::AwaitExpression(awaited) => summarize(&awaited.argument, out),
        Expression::ArrayExpression(array) => elements_of(array, out),
        Expression::ObjectExpression(object) => properties_of(object, out),
        Expression::Identifier(id) => {
            out.names.insert((id.name.to_string(), None));
        }
        Expression::ChainExpression(chain) => chained(&chain.expression, out),
        other => member_or_unknown(other.as_member_expression(), out),
    }
}

/// A shape that cannot hold text at all.
fn never_text(expr: &Expression<'_>) -> bool {
    match expr {
        Expression::BinaryExpression(sum) => sum.operator != BinaryOperator::Addition,
        _ => matches!(
            expr,
            Expression::NumericLiteral(_)
                | Expression::BigIntLiteral(_)
                | Expression::BooleanLiteral(_)
                | Expression::NullLiteral(_)
                | Expression::RegExpLiteral(_)
                | Expression::UnaryExpression(_)
                | Expression::UpdateExpression(_)
                | Expression::ArrowFunctionExpression(_)
                | Expression::FunctionExpression(_)
        ),
    }
}

/// A single word, such as a savepoint label, is no statement.
fn can_be_statement(text: &StringLiteral<'_>) -> bool {
    text.value
        .as_str()
        .is_none_or(|text| text.trim().contains(char::is_whitespace))
}

fn either(left: &Expression<'_>, right: &Expression<'_>, out: &mut SqlSummary) {
    summarize(left, out);
    summarize(right, out);
}

fn chained(element: &ChainElement<'_>, out: &mut SqlSummary) {
    match element {
        ChainElement::TSNonNullExpression(inner) => summarize(&inner.expression, out),
        element => member_or_unknown(element.as_member_expression(), out),
    }
}

fn elements_of(array: &ArrayExpression<'_>, out: &mut SqlSummary) {
    for element in &array.elements {
        if let ArrayExpressionElement::SpreadElement(spread) = element {
            summarize(&spread.argument, out);
        } else if let Some(expr) = element.as_expression() {
            summarize(expr, out);
        }
    }
}

fn properties_of(object: &ObjectExpression<'_>, out: &mut SqlSummary) {
    for property in &object.properties {
        match property {
            // A copy carries what a property read of the source gives.
            ObjectPropertyKind::SpreadProperty(spread) => read_of(&spread.argument, "", out),
            ObjectPropertyKind::ObjectProperty(p) => summarize(&p.value, out),
            ObjectPropertyKind::MethodProperty(method) => {
                out.possible |= method.kind == ObjectMethodKind::Get;
            }
        }
    }
}

/// A shape that is neither listed nor a member read can be SQL.
fn member_or_unknown(member: Option<&MemberExpression<'_>>, out: &mut SqlSummary) {
    match member {
        Some(member) => member_of(member, out),
        None => out.possible = true,
    }
}

/// A property is judged by the object it is read from.
fn member_of(member: &MemberExpression<'_>, out: &mut SqlSummary) {
    let object = unwrap_ts_wrappers(member.object());
    match object.as_member_expression() {
        Some(inner) => member_of(inner, out),
        None => {
            // A property with no fixed name is still a property.
            let property = member.static_property_name();
            let property = property.and_then(|name| name.as_str()).unwrap_or_default();
            read_of(object, property, out);
        }
    }
}

fn read_of(object: &Expression<'_>, property: &str, out: &mut SqlSummary) {
    let mut read = SqlSummary::default();
    summarize(object, &mut read);
    read.read_property(property);
    out.join(&read);
}
