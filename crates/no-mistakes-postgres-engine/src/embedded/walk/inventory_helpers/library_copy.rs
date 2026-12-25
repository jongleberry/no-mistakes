//! A copy of an object built once, `const next = { ...settings }`, given to the
//! library.

use super::body::{BodyWalker, TrackedBinding};
use super::body_proof::Held;
use super::body_spread::Fields;
use super::library_built::{built, Built, Property, Value};
use oxc_ast::ast::{CallExpression, Expression};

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

impl<'a> BodyWalker<'a, '_> {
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
