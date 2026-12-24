//! A queue held as a default import or as a member of a namespace import.
use super::QueueVisitor;
use crate::extract_helpers::literal_expr;
use crate::extract_model::LocalQueue;
use crate::facts::class_fields::BOUND_DEFAULT;
use oxc_ast::ast::{Argument, Expression};

/// Keeps these references apart from imported names, so that a direct call on
/// the import is read as before.
const PREFIX: &str = "bound:";

impl QueueVisitor<'_> {
    /// What only cross-file resolution can tell is a queue: `emailQueue` from
    /// `import emailQueue from`, or `queues.orders` from `import * as queues`.
    pub(super) fn import_reference(&mut self, value: &Expression<'_>) -> Option<LocalQueue> {
        let (reference, specifier, imported) = match value {
            Expression::Identifier(id) => {
                let name = id.name.as_str();
                if self.lexical_binding(name, id.span.start).is_some() {
                    return None;
                }
                let import = self
                    .facts
                    .imports
                    .iter()
                    .find(|import| import.local == name && import.imported == "default")?;
                (
                    name.to_string(),
                    import.source.clone(),
                    BOUND_DEFAULT.to_string(),
                )
            }
            Expression::StaticMemberExpression(member) => {
                let Expression::Identifier(id) = member.object.get_inner_expression() else {
                    return None;
                };
                let name = id.name.as_str();
                if self.lexical_binding(name, id.span.start).is_some() {
                    return None;
                }
                let specifier = self.namespace_imports.get(name)?.clone();
                let property = member.property.name.to_string();
                let imported = match property.as_str() {
                    "default" => BOUND_DEFAULT.to_string(),
                    _ => property.clone(),
                };
                (format!("{name}.{property}"), specifier, imported)
            }
            _ => return None,
        };
        let key = format!("{PREFIX}{reference}");
        self.facts
            .string_imports
            .insert(key.clone(), (specifier, imported));
        Some(LocalQueue::ImportedQueue(key))
    }
}

impl QueueVisitor<'_> {
    /// `export default new Queue("name")` has no binding. Only a held default
    /// import looks it up.
    pub(crate) fn note_default_queue(&mut self, value: &Expression<'_>) {
        let Expression::NewExpression(queue) = value else {
            return;
        };
        if !self.is_queue_constructor(&queue.callee) {
            return;
        }
        let name = queue.arguments.first().and_then(Argument::as_expression);
        if let Some(name) = name.and_then(|name| literal_expr(name, &self.const_strings)) {
            let exports = &mut self.facts.queue_exports;
            exports.insert(BOUND_DEFAULT.to_string(), name);
        }
    }
}
