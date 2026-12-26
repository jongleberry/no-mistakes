//! A copy of an object built once, `const next = { ...settings }`, given to the
//! library.

use super::body::{BodyWalker, TrackedBinding};
use super::body_proof::Held;
use super::body_spread::Fields;
use super::library_built::{built, Built, Property, Value};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, ObjectPropertyKind};
use oxc_span::Span;

/// The properties of an object whose fields are known. What is known to be another
/// executor says as little about the followed one as a literal does.
pub(super) fn properties(fields: &Fields) -> Vec<Property> {
    let property = |(key, held): &(String, Held)| {
        let value = match held {
            Held::Executor(binding) => Value::Executor {
                binding: binding.clone(),
                member: false,
            },
            Held::Another => Value::Literal,
            Held::Holder(_) | Held::Unread => Value::Other,
        };
        Property::Keyed(Some(key.clone()), value)
    };
    fields.iter().map(property).collect()
}

/// The property `key: value` of an object written at the call.
pub(super) fn written<'a>(
    walker: &BodyWalker<'a, '_>,
    key: Option<String>,
    value: &Expression<'a>,
) -> Property {
    let written = match super::library_built::value(walker, value) {
        // `query: undefined` takes the place of a transaction before it.
        Value::Other
            if key.as_deref() == Some("query") && matches!(walker.held(value), Held::Another) =>
        {
            Value::Literal
        }
        written => written,
    };
    Property::Keyed(key, written)
}

/// The executors that `value` names through a copy. A call that does not follow
/// them is a gap at the copy, which is where an unread copy is reported.
pub(super) fn copied(walker: &BodyWalker<'_, '_>, value: &Expression<'_>) -> Vec<TrackedBinding> {
    built(walker, value)
        .filter(|built| !built.plain)
        .into_iter()
        .flat_map(Built::executors)
        .filter(|(_, binding)| binding.gap.is_some())
        .map(|(_, binding)| binding.clone())
        .collect()
}

/// Whether an argument of `call` is a copy or is written with a spread, which the
/// recorder of executor calls does not read.
pub(super) fn holds_copy(walker: &BodyWalker<'_, '_>, call: &CallExpression<'_>) -> bool {
    let mut values = call.arguments.iter().filter_map(|a| a.as_expression());
    values.any(|value| match unwrap_ts_wrappers(value) {
        Expression::ObjectExpression(object) => object
            .properties
            .iter()
            .any(|property| matches!(property, ObjectPropertyKind::SpreadProperty(_))),
        value => !copied(walker, value).is_empty(),
    })
}

impl<'a> BodyWalker<'a, '_> {
    /// SQL in `span` runs on a transaction opened in this file.
    pub(super) fn note_opened_sql(&mut self, span: Span) {
        if !self.ctx.opened.is_empty() {
            self.out.opened_sql.push((span.start, span.end));
        }
    }

    /// Destructured callback span inside a transaction opened in this file.
    pub(super) fn note_opened_destructured_cb(&mut self, span: Span) {
        if !self.ctx.opened.is_empty() {
            self.out
                .opened_destructured_cbs
                .push((span.start, span.end));
        }
    }

    /// Leave a gap for each executor that `call` receives through a copy.
    pub(super) fn mark_copied(&mut self, call: &CallExpression<'a>) -> bool {
        let values = call.arguments.iter().filter_map(|a| a.as_expression());
        let copied: Vec<_> = values.flat_map(|value| copied(self, value)).collect();
        let found = !copied.is_empty();
        for binding in copied {
            self.mark_unresolved(binding, call.span);
        }
        found
    }
}
