use super::QueueVisitor;
use crate::extract_helpers::literal_expr;
use crate::extract_model::{LocalQueue, ProducerBinding};
use no_mistakes_ts_analysis::ts_queues::object_bindings::ObjectBinding;
use oxc_ast::ast::{Argument, Expression};

#[path = "field_name.rs"]
mod field_name;

impl<'a> QueueVisitor<'a> {
    pub(crate) fn resolve_queue_name_arg(
        &mut self,
        arg: &Argument<'_>,
    ) -> (Option<String>, Option<String>) {
        arg.as_expression()
            .map(|expr| self.resolve_queue_name_expr(expr))
            .unwrap_or((None, None))
    }

    pub(super) fn resolve_queue_name_expr(
        &mut self,
        expr: &Expression<'_>,
    ) -> (Option<String>, Option<String>) {
        if let Some(value) = literal_expr(expr, &self.const_strings) {
            return (Some(value), None);
        }
        if let Expression::Identifier(id) = expr {
            if self.facts.string_imports.contains_key(id.name.as_str()) {
                return (None, Some(id.name.to_string()));
            }
        }
        let Expression::StaticMemberExpression(member) = expr.get_inner_expression() else {
            return (None, None);
        };
        let Expression::Identifier(object) = member.object.get_inner_expression() else {
            return (None, None);
        };
        if member.property.name == "name" {
            match self.local_queue(object.name.as_str(), object.span.start) {
                Some(LocalQueue::Known(queue_name)) => return (Some(queue_name), None),
                Some(LocalQueue::ImportedName(imported) | LocalQueue::ImportedQueue(imported)) => {
                    return (None, Some(imported));
                }
                None => {}
            }
        }
        if let Some(specifier) = self.namespace_imports.get(object.name.as_str()).cloned() {
            let member_name = member.property.name.as_str();
            let binding = format!("{}.{member_name}", object.name);
            self.facts
                .string_imports
                .insert(binding.clone(), (specifier, member_name.to_string()));
            return (None, Some(binding));
        }
        (None, None)
    }
    /// The queue field that `this.<field>` reads, if it is one.
    pub(crate) fn field_binding(&self, object: &Expression<'_>) -> Option<ProducerBinding> {
        self.fields.receiver(object).map(ProducerBinding::Local)
    }

    pub fn producer_binding(&self, name: &str, at: u32) -> ProducerBinding {
        match self.lexical_binding(name, at) {
            // `const queue = this.queue` is the field itself. A `let` records no
            // initializer, so it is never followed, reassigned or not.
            Some(binding) => ProducerBinding::Local(
                binding
                    .init
                    .and_then(|init| self.fields.receiver(init))
                    .unwrap_or(binding.resolve_at),
            ),
            None => ProducerBinding::Named(name.to_string()),
        }
    }

    pub(crate) fn lexical_binding(&self, name: &str, at: u32) -> Option<&ObjectBinding<'a>> {
        ObjectBinding::in_scope(self.object_bindings.named(name), name, at)
    }

    pub fn local_queue(&self, name: &str, at: u32) -> Option<LocalQueue> {
        if let Some(binding) = self.lexical_binding(name, at) {
            return self
                .facts
                .queue_declarations
                .get(&binding.resolve_at)
                .cloned();
        }
        self.facts
            .string_imports
            .contains_key(name)
            .then(|| LocalQueue::ImportedQueue(name.to_string()))
    }

    /// Records a module-level queue by its binding name, also when the queue's
    /// own name is unknown. Returns whether the binding is module-level.
    pub(crate) fn note_module_queue(&mut self, name: &str, declaration: u32) -> bool {
        let module_binding = self.object_bindings.named(name).iter().any(|binding| {
            binding.name == name && binding.resolve_at == declaration && binding.scope_depth == 0
        });
        if module_binding {
            self.facts
                .queue_binding_declarations
                .insert(name.to_string(), declaration);
        }
        module_binding
    }

    pub fn note_queue_declaration(&mut self, name: &str, declaration: u32, queue: LocalQueue) {
        if self.note_module_queue(name, declaration) {
            match &queue {
                LocalQueue::Known(queue_name) => {
                    self.facts
                        .queue_bindings
                        .insert(name.to_string(), queue_name.clone());
                    // `export { name }` copies this binding later. A private queue
                    // is not the export that reuses its name.
                    if self.facts.exported_values.contains(name) {
                        self.facts
                            .queue_exports
                            .insert(name.to_string(), queue_name.clone());
                    }
                }
                LocalQueue::ImportedName(imported) => {
                    self.facts
                        .pending_queue_bindings
                        .insert(name.to_string(), imported.clone());
                }
                LocalQueue::ImportedQueue(local) => {
                    self.facts
                        .imported_queue_aliases
                        .insert(name.to_string(), local.clone());
                    if self.facts.exported_values.contains(name) {
                        self.facts.reexports.push((name.to_string(), local.clone()));
                    }
                }
            }
        }
        self.facts.queue_declarations.insert(declaration, queue);
    }
}
