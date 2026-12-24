//! A library function given its SQL first and, besides that, only the
//! transaction: the SQL is judged like the SQL of an executor call.

use super::body::BodyWalker;
use super::body_alias::resolve_tracked_expr;
use super::library_sql_text::can_start_statement;
use super::model::ExecutorOrigin;
use crate::embedded::walk::{resolve, ScopeVisitor};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, ObjectPropertyKind};

/// The values after the first argument, or `None` when one is a spread or an
/// object the analyzer cannot list.
fn other_values<'a, 'b>(call: &'b CallExpression<'a>) -> Option<Vec<&'b Expression<'a>>> {
    let mut out = Vec::new();
    for argument in call.arguments.iter().skip(1) {
        match unwrap_ts_wrappers(argument.as_expression()?) {
            Expression::ObjectExpression(object) => {
                for property in &object.properties {
                    let ObjectPropertyKind::ObjectProperty(property) = property else {
                        return None;
                    };
                    out.push(unwrap_ts_wrappers(&property.value));
                }
            }
            value => out.push(value),
        }
    }
    Some(out)
}

fn is_literal(value: &Expression<'_>) -> bool {
    matches!(
        value,
        Expression::NumericLiteral(_) | Expression::BooleanLiteral(_) | Expression::NullLiteral(_)
    )
}

/// Inside a helper: the transaction the library runs the SQL on. Only SQL
/// written at the call is read: a name, a call or an object may be anything.
pub(super) fn helper_origins(
    walker: &BodyWalker<'_, '_>,
    call: &CallExpression<'_>,
) -> Option<Vec<ExecutorOrigin>> {
    let sql = call.arguments.first()?.as_expression()?;
    if !matches!(
        unwrap_ts_wrappers(sql),
        Expression::StringLiteral(_)
            | Expression::TemplateLiteral(_)
            | Expression::TaggedTemplateExpression(_)
    ) {
        return None;
    }
    let mut origins = Vec::new();
    for value in other_values(call)? {
        if is_literal(value) {
            continue;
        }
        let mut origin = resolve_tracked_expr(walker, value)?.origin;
        // `query.client` is the transaction's own, `options.batchSize` is not:
        // which one this is depends on what the caller passes.
        if let Expression::StaticMemberExpression(_) = value {
            if let ExecutorOrigin::ParamProp(index, key) = &origin {
                if key != "query" {
                    origin = ExecutorOrigin::ParamMember(*index, key.clone());
                }
            }
        }
        origins.push(origin);
    }
    (!origins.is_empty()).then_some(origins)
}

impl ScopeVisitor<'_> {
    fn is_transaction_value(&self, value: &Expression<'_>) -> bool {
        self.proven_executor(value)
            || matches!(value, Expression::StaticMemberExpression(member) if self.proven_executor(&member.object))
    }

    /// Where the transaction is proven: records the SQL as an executor call.
    pub(in crate::embedded::walk) fn record_library_sql(&mut self, call: &CallExpression<'_>) {
        let Expression::Identifier(id) = unwrap_ts_wrappers(&call.callee) else {
            return;
        };
        let name = id.name.to_string();
        if !self.inventory_helpers.library.contains(&name)
            || self.binding(&name).is_some()
            || self.proven_executor(&call.callee)
        {
            return;
        }
        let Some(sql) = call.arguments.first().and_then(|a| a.as_expression()) else {
            return;
        };
        let only_transaction = other_values(call).is_some_and(|values| {
            values.iter().any(|value| self.is_transaction_value(value))
                && values
                    .iter()
                    .all(|value| is_literal(value) || self.is_transaction_value(value))
        });
        if self.is_transaction_value(sql) || !only_transaction {
            return;
        }
        let query = resolve::executor_call(self, call, name.clone());
        // A single word, such as a savepoint name, is not SQL, and neither is
        // text whose first word cannot start a statement.
        let written = matches!(
            unwrap_ts_wrappers(sql),
            Expression::TaggedTemplateExpression(_)
        ) || query
            .sql_text
            .as_deref()
            .is_some_and(|text| text.contains(char::is_whitespace) && can_start_statement(text));
        if written && !query.is_unanalyzable() {
            resolve::push_confirmed(self, call, name);
        }
    }
}
