//! A library function declared to take SQL, given that and, besides it, only
//! the transaction: the SQL is judged like the SQL of an executor call.

use super::body::BodyWalker;
use super::library_built::{literal, value as single, Literal, Property, Value};
use super::model::ExecutorOrigin;
use crate::embedded::walk::{resolve, ScopeVisitor};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, ObjectPropertyKind};

/// The values besides the statement, or `None` when one is a spread or an
/// object the analyzer cannot list.
fn other_values<'a, 'b>(
    call: &'b CallExpression<'a>,
    statement: usize,
) -> Option<Vec<&'b Expression<'a>>> {
    let mut out = Vec::new();
    for (position, argument) in call.arguments.iter().enumerate() {
        let value = unwrap_ts_wrappers(argument.as_expression()?);
        if position == statement {
            continue;
        }
        match value {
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

/// Text beside the statement is a key or a label: the library runs one
/// statement, and the configuration says which.
fn is_literal(value: &Expression<'_>) -> bool {
    matches!(
        value,
        Expression::NumericLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::NullLiteral(_)
            | Expression::StringLiteral(_)
            | Expression::TemplateLiteral(_)
    )
}

/// Inside a helper: the transaction the library runs the SQL on. Only SQL
/// written at the call is read: a name, a call or an object may be anything.
pub(super) fn helper_origins(
    walker: &BodyWalker<'_, '_>,
    call: &CallExpression<'_>,
    statement: usize,
) -> Option<Vec<ExecutorOrigin>> {
    let sql = call.arguments.get(statement)?.as_expression()?;
    if !matches!(
        unwrap_ts_wrappers(sql),
        Expression::StringLiteral(_)
            | Expression::TemplateLiteral(_)
            | Expression::TaggedTemplateExpression(_)
    ) {
        return None;
    }
    let mut origins = Vec::new();
    for (position, argument) in call.arguments.iter().enumerate() {
        if position == statement {
            continue;
        }
        let argument = argument.as_expression()?;
        let values = match literal(walker, argument) {
            Some(Literal(properties)) => properties
                .into_iter()
                .map(|property| match property {
                    Property::Keyed(_, value) => Some(value),
                    Property::Spread(..) => None,
                })
                .collect::<Option<Vec<_>>>()?,
            None => vec![single(walker, argument)],
        };
        for value in values {
            let (binding, member) = match value {
                Value::Literal => continue,
                Value::Executor { binding, member } => (binding, member),
                Value::Other => return None,
            };
            let mut origin = binding.origin;
            // `query.client` is the transaction's own, `options.batchSize` is
            // not: which one this is depends on what the caller passes.
            if member {
                if let ExecutorOrigin::ParamProp(index, key) = &origin {
                    if key != "query" {
                        origin = ExecutorOrigin::ParamMember(*index, key.clone());
                    }
                }
            }
            origins.push(origin);
        }
    }
    (!origins.is_empty()).then_some(origins)
}

impl ScopeVisitor<'_> {
    fn is_transaction_value(&self, value: &Expression<'_>) -> bool {
        self.proven_executor(value)
            || matches!(value, Expression::StaticMemberExpression(member) if self.proven_executor(&member.object))
            || matches!(value, Expression::Identifier(id) if self.holds_transaction(id.name.as_str()))
    }

    fn holds_transaction(&self, name: &str) -> bool {
        let frames = self.literal_objects.held.iter().zip(&self.scopes);
        let owner = frames.rev().find(|(_, scope)| scope.contains_key(name));
        owner.is_some_and(|(held, _)| held.contains(name))
    }

    /// Remembers a `const` object that, written at a declared call, would let
    /// its SQL be read: the transaction, and besides it only literals.
    pub(in crate::embedded::walk) fn note_held_object(
        &mut self,
        init: &Expression<'_>,
        scope_index: usize,
        name: &str,
    ) {
        let Expression::ObjectExpression(object) = unwrap_ts_wrappers(init) else {
            return;
        };
        let mut transaction = false;
        for property in &object.properties {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                return;
            };
            let value = unwrap_ts_wrappers(&property.value);
            if self.is_transaction_value(value) {
                transaction = true;
            } else if !is_literal(value) {
                return;
            }
        }
        if let Some(held) = self.literal_objects.held.get_mut(scope_index) {
            if transaction {
                held.insert(name.to_owned());
            }
        }
    }

    /// The SQL a helper's summary reads at this call: the declared argument of
    /// a library function, and the first one otherwise.
    pub(in crate::embedded::walk) fn helper_query(
        &self,
        call: &CallExpression<'_>,
    ) -> crate::embedded::EmbeddedSqlCall {
        let position = match unwrap_ts_wrappers(&call.callee) {
            Expression::Identifier(id) if self.binding(id.name.as_str()).is_none() => self
                .inventory_helpers
                .library_statements
                .get(id.name.as_str())
                .copied()
                .flatten()
                .unwrap_or(0),
            _ => 0,
        };
        resolve::executor_call_at(self, call, String::new(), position)
    }

    /// Where the transaction is proven: records the SQL as an executor call.
    pub(in crate::embedded::walk) fn record_library_sql(&mut self, call: &CallExpression<'_>) {
        let Expression::Identifier(id) = unwrap_ts_wrappers(&call.callee) else {
            return;
        };
        let name = id.name.to_string();
        let Some(&Some(statement)) = self.inventory_helpers.library_statements.get(&name) else {
            return;
        };
        if self.binding(&name).is_some() || self.proven_executor(&call.callee) {
            return;
        }
        let Some(sql) = call
            .arguments
            .get(statement)
            .and_then(|a| a.as_expression())
        else {
            return;
        };
        let only_transaction = other_values(call, statement).is_some_and(|values| {
            values.iter().any(|value| self.is_transaction_value(value))
                && values
                    .iter()
                    .all(|value| is_literal(value) || self.is_transaction_value(value))
        });
        if self.is_transaction_value(sql) || !only_transaction {
            return;
        }
        let query = resolve::executor_call_at(self, call, name.clone(), statement);
        if !query.is_unanalyzable() {
            resolve::push_confirmed_at(self, call, name, statement);
        }
    }
}
