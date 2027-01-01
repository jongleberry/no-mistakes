//! A queue held as, or called directly on, a default import or a member of a namespace import.
use super::QueueVisitor;
use crate::extract_model::{LocalQueue, ProducerBinding};
use crate::facts::class_fields::BOUND_DEFAULT;
use oxc_ast::ast::{Argument, Expression};

/// Keeps these references apart from imported names, which direct calls on an
/// import use.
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
            Expression::StaticMemberExpression(_) => self.namespace_member(value)?,
            _ => return None,
        };
        let key = format!("{PREFIX}{reference}");
        self.facts
            .string_imports
            .insert(key.clone(), (specifier, imported));
        Some(LocalQueue::ImportedQueue(key))
    }

    pub(super) fn namespace_member(
        &self,
        value: &Expression<'_>,
    ) -> Option<(String, String, String)> {
        use no_mistakes_ts_facts::ast::namespace_path::{receiver, through, COMPUTED};
        let (name, at, members) = receiver(value)?;
        if self.lexical_binding(name, at).is_some() || members.contains(COMPUTED) {
            return None;
        }
        let (source, imported) = if let Some(source) = self.namespace_imports.get(name) {
            (source, "*")
        } else {
            let import = self.facts.imports.iter().find(|i| i.local == name)?;
            (&import.source, import.imported.as_str())
        };
        let mut requested = through(imported, &members);
        if requested == "default" {
            requested = BOUND_DEFAULT.to_owned();
        }
        let reference = format!("{name}.{members}");
        Some((reference, source.clone(), requested))
    }

    /// What `<object>.add(...)` enqueues to when `object` is more than a name:
    /// `this.queue`, or a member of an import. A local variable that hides the
    /// import is not one.
    pub(crate) fn member_receiver(
        &mut self,
        object: &Expression<'_>,
        at: u32,
    ) -> Option<ProducerBinding> {
        if let Some(field) = self.field_binding(object) {
            return Some(field);
        }
        if let Some(id) = self.member_field(object) {
            return Some(ProducerBinding::Local(id));
        }
        // A reassigned imported owner must not fall through to a namespace
        // producer just because the spelling also fits a re-export.
        if let Expression::StaticMemberExpression(member) = object.get_inner_expression() {
            let written = match member.object.get_inner_expression() {
                Expression::Identifier(id) => self.fields.owners.written(
                    &id.name,
                    crate::extract_job_id::referenced_symbol(self, id),
                    self.scoping,
                ),
                value => self.namespace_member(value).is_some_and(|(key, _, _)| {
                    self.fields.owners.written(&key, None, self.scoping)
                }),
            };
            if written {
                return None;
            }
        }
        if let Some((reference, specifier, imported)) = self.namespace_member(object) {
            // Resolution finds the queue by this name.
            self.facts
                .string_imports
                .entry(reference.clone())
                .or_insert((specifier, imported));
            return Some(ProducerBinding::Named(reference));
        }
        let binding = self.imported_member_binding(object)?;
        let (root, _) = binding.split_once('.')?;
        if self.lexical_binding(root, at).is_some() {
            return None;
        }
        Some(ProducerBinding::Named(binding))
    }
}

impl<'a> QueueVisitor<'a> {
    /// `export default new Queue("name")` has no binding. Both held default imports
    /// and direct namespace calls such as `queues.default.add(...)` look it up.
    pub(crate) fn note_default_queue(&mut self, value: &Expression<'a>) {
        self.inline_queue("default", BOUND_DEFAULT, value);
    }

    pub(super) fn inline_queue(&mut self, binding: &str, exported: &str, value: &Expression<'a>) {
        let Expression::NewExpression(queue) = value else {
            return;
        };
        if !self.is_queue_constructor(&queue.callee) {
            return;
        }
        let name = queue.arguments.first().and_then(Argument::as_expression);
        if let Some(name) = name.and_then(|name| self.string_name(name).0) {
            self.fields.claimed.insert(queue.span.start);
            self.facts
                .queue_declarations
                .insert(queue.span.start, LocalQueue::Known(name.clone()));
            crate::job_options::note_constructed_defaults(self, queue.span.start, queue);
            self.facts
                .queue_binding_declarations
                .insert(binding.into(), queue.span.start);
            self.facts
                .queue_bindings
                .insert(binding.into(), name.clone());
            let exports = &mut self.facts.queue_exports;
            exports.insert(exported.into(), name);
        }
    }
}

impl QueueVisitor<'_> {
    pub(super) fn note_namespace_params(
        &mut self,
        span: oxc_span::Span,
        params: &oxc_ast::ast::FormalParameters<'_>,
    ) {
        use oxc_ast::ast::{BindingPattern, TSType, TSTypeQueryExprName};
        for param in &params.items {
            let BindingPattern::BindingIdentifier(binding) = &param.pattern else {
                continue;
            };
            let Some(annotation) = &param.type_annotation else {
                continue;
            };
            let TSType::TSTypeQuery(query) = &annotation.type_annotation else {
                continue;
            };
            let TSTypeQueryExprName::IdentifierReference(id) = &query.expr_name else {
                continue;
            };
            if let Some(source) = self.namespace_imports.get(id.name.as_str()) {
                self.facts.forwarding.namespace_aliases.push((
                    span,
                    binding.name.to_string(),
                    source.clone(),
                ));
            }
        }
    }

    pub(super) fn note_namespace_fields(&mut self, class: &oxc_ast::ast::Class<'_>) {
        for element in &class.body.body {
            let oxc_ast::ast::ClassElement::PropertyDefinition(field) = element else {
                continue;
            };
            let Some(Expression::Identifier(id)) = &field.value else {
                continue;
            };
            if let (Some(name), Some(source)) = (
                field.key.static_name(),
                self.namespace_imports.get(id.name.as_str()),
            ) {
                self.facts.forwarding.namespace_aliases.push((
                    class.span,
                    format!("this.{}", name.as_str().unwrap_or_default()),
                    source.clone(),
                ));
            }
        }
    }
}
