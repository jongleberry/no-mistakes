//! What an options object still holds of the executor it was made from.

use super::body::{BodyWalker, TrackedBinding};
use super::body_alias::resolve_tracked_expr;
use super::body_proof::Held;
use super::body_spread::{static_name, Later};
use super::model::ExecutorOrigin;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectPropertyKind};
use oxc_ast_visit::Visit;

impl<'a> BodyWalker<'a, '_> {
    /// `origin` without the properties that `properties` replace after a spread.
    pub(super) fn without_replaced(
        &self,
        origin: ExecutorOrigin,
        properties: &[ObjectPropertyKind<'a>],
    ) -> ExecutorOrigin {
        let (index, mut keys) = match origin {
            ExecutorOrigin::Param(index) => (index, Vec::new()),
            ExecutorOrigin::Rest(index, keys) => (index, keys),
            other => return other,
        };
        keys.extend(properties.iter().filter_map(|property| {
            match property {
                ObjectPropertyKind::ObjectProperty(p) => static_name(&p.key)
                    .filter(|_| self.replaces(&self.held(&p.value)) == Later::Replaces),
                _ => None,
            }
        }));
        if keys.is_empty() {
            ExecutorOrigin::Param(index)
        } else {
            ExecutorOrigin::Rest(index, keys)
        }
    }

    /// The executor in `{ query: tx }`, an object that runs SQL through `.query`
    /// just as the executor itself does.
    pub(super) fn query_holder(&self, value: &Expression<'a>) -> Option<TrackedBinding> {
        let inline;
        let fields = match unwrap_ts_wrappers(value) {
            Expression::ObjectExpression(object) => {
                inline = self.object_fields(object)?;
                &inline
            }
            value => self.known_fields(value)?,
        };
        let mut held = fields
            .iter()
            .filter_map(|(key, held)| Some((key, held.any_executor()?, held)));
        match (held.next(), held.next()) {
            (Some((key, binding, Held::Executor(_))), None) if key == "query" => {
                Some(binding.clone())
            }
            _ => None,
        }
    }

    /// Visit what an inline options object holds beside its executor.
    pub(super) fn visit_other_fields(&mut self, value: &Expression<'a>) {
        let Expression::ObjectExpression(object) = unwrap_ts_wrappers(value) else {
            return;
        };
        for property in &object.properties {
            if let ObjectPropertyKind::ObjectProperty(p) = property {
                if resolve_tracked_expr(self, &p.value).is_none() {
                    self.visit_expression(&p.value);
                }
            }
        }
    }
}
