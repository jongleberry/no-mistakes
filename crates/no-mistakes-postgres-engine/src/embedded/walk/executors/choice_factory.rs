//! Factory calls used as arms of a direct executor choice.
use super::{unwrap_ts_wrappers, Expression, ScopeVisitor};

use crate::embedded::receiver_types::Choice;

impl ScopeVisitor<'_> {
    pub(super) fn factory_call(&self, value: &Expression<'_>) -> Option<Choice> {
        let Expression::CallExpression(call) = unwrap_ts_wrappers(value) else {
            return None;
        };
        let Expression::Identifier(id) = unwrap_ts_wrappers(&call.callee) else {
            return None;
        };
        let name = id.name.as_str();
        let name = if let Some(factory) = self.functions.returned_factories.get(name) {
            if self.shadowed_locally(name) {
                return None;
            }
            factory.as_str()
        } else if self.binding(name).is_none() {
            name
        } else {
            return None;
        };
        if self.scoped.factories.contains(name) {
            return Some(Choice::known(None));
        }
        self.scoped
            .provisional_factories
            .get(name)
            .cloned()
            .map(Choice::relative)
    }
}
