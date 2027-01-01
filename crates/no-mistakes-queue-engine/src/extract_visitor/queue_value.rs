//! What a variable or class field holds when its value is a queue.
use super::QueueVisitor;
use crate::extract_job_id;
use crate::extract_model::{HeldNote, LocalQueue, ProducerBinding, QueueLibrary};
use oxc_ast::ast::{Expression, NewExpression};

/// Whether the bound value may also be judged for invalid job ids.
#[derive(Clone, Copy)]
pub(in crate::extract_visitor) enum Bound {
    Queue,
    Flow,
    None,
}

impl<'a> QueueVisitor<'a> {
    /// Records `declaration` as a queue or flow producer when `value` is one.
    pub(in crate::extract_visitor) fn bind_queue_value(
        &mut self,
        name: &str,
        declaration: u32,
        value: &Expression<'a>,
    ) -> Bound {
        match value {
            Expression::NewExpression(new_expr) => {
                self.bind_constructed(name, declaration, new_expr)
            }
            Expression::CallExpression(call_expr) => {
                if crate::extract_factory::note_queue_binding(self, name, call_expr, declaration)
                    && extract_job_id::is_imported_callee(self, &call_expr.callee)
                {
                    return Bound::Queue;
                }
                Bound::None
            }
            Expression::Identifier(id) => {
                let local = self.local_queue(id.name.as_str(), id.span.start);
                let Some(queue) = local.or_else(|| self.import_reference(value)) else {
                    return Bound::None;
                };
                let source = self
                    .lexical_binding(id.name.as_str(), id.span.start)
                    .map(|binding| binding.resolve_at);
                if source.is_some_and(|at| self.facts.broadcast_declarations.contains(&at)) {
                    self.facts.broadcast_declarations.insert(declaration);
                }
                let library =
                    source.and_then(|at| self.facts.queue_declaration_libraries.get(&at).copied());
                if let Some(library) = library {
                    self.facts
                        .queue_declaration_libraries
                        .insert(declaration, library);
                }
                self.note_queue_declaration(name, declaration, queue);
                if extract_job_id::queue_identifier(self, id) {
                    return Bound::Queue;
                }
                Bound::None
            }
            Expression::StaticMemberExpression(_) => self.bind_member(name, declaration, value),
            _ => Bound::None,
        }
    }

    /// `const queue = queues.orders`. Its job ids are judged once the import resolves.
    fn bind_member(&mut self, name: &str, declaration: u32, value: &Expression<'a>) -> Bound {
        let Some(queue) = self.import_reference(value) else {
            return Bound::None;
        };
        self.note_queue_declaration(name, declaration, queue);
        Bound::Queue
    }

    fn bind_constructed(
        &mut self,
        name: &str,
        declaration: u32,
        new_expr: &NewExpression<'a>,
    ) -> Bound {
        if self.is_flow_constructor(&new_expr.callee) {
            self.flow_bindings.insert(declaration);
            if extract_job_id::is_imported_callee(self, &new_expr.callee) {
                return Bound::Flow;
            }
            return Bound::None;
        }
        if !self.is_queue_constructor(&new_expr.callee) {
            self.pending_stream(name, declaration, new_expr);
            return Bound::None;
        }
        if self.is_broadcast_constructor(&new_expr.callee, "Broadcast") {
            self.facts.broadcast_declarations.insert(declaration);
        }
        let library = if let Some((source, _)) = self.requires.resolve(&new_expr.callee) {
            QueueLibrary::source(&source)
        } else if let Expression::Identifier(id) = new_expr.callee.get_inner_expression() {
            self.facts
                .imports
                .iter()
                .find(|import| {
                    import.local == id.name.as_str()
                        && crate::extract_helpers::is_queue_class(&import.source, &import.imported)
                })
                .and_then(|import| QueueLibrary::source(&import.source))
        } else {
            self.namespace_queue_source(&new_expr.callee)
                .and_then(QueueLibrary::source)
        };
        if let Some(library) = library {
            self.facts
                .queue_declaration_libraries
                .insert(declaration, library);
        }
        let (queue_name, queue_import) = new_expr
            .arguments
            .first()
            .map(|arg| self.resolve_queue_name_arg(arg))
            .unwrap_or((None, None));
        let queue = queue_name
            .map(LocalQueue::Known)
            .or_else(|| queue_import.map(LocalQueue::ImportedName));
        let mut bound = Bound::None;
        if let Some(queue) = queue {
            self.note_queue_declaration(name, declaration, queue);
            if extract_job_id::is_imported_callee(self, &new_expr.callee) {
                bound = Bound::Queue;
            }
        } else {
            self.note_module_queue(name, declaration);
        }
        crate::job_options::note_constructed_defaults(self, declaration, new_expr);
        bound
    }

    pub(crate) fn note_new_expression(&mut self, new_expr: &NewExpression<'a>) {
        self.note_constructed_worker(new_expr);
        // A queue that no variable or field owns still has constructor defaults.
        if self.is_queue_constructor(&new_expr.callee)
            && !self.fields.claimed.contains(&new_expr.span.start)
        {
            crate::job_options::note_unbound_defaults(self, new_expr);
        }
    }

    /// Runs `note`. For a call on a field that may only alias an import, what
    /// it reports is kept aside until the import is known to be a queue.
    pub(crate) fn hold_imported_notes(
        &mut self,
        binding: &ProducerBinding,
        note: impl FnOnce(&mut Self),
    ) {
        let checks = self.facts.checks.len();
        let abstentions = self.facts.debounce_ttl_abstentions.len();
        note(self);
        let ProducerBinding::Local(field) = *binding else {
            return;
        };
        if !self.fields.maybe_imported.contains(&field) {
            return;
        }
        let checks = self.facts.checks.split_off(checks);
        let lines = self.facts.debounce_ttl_abstentions.split_off(abstentions);
        let notes = checks
            .into_iter()
            .map(HeldNote::Check)
            .chain(lines.into_iter().map(HeldNote::DebounceAbstention));
        self.facts
            .class_fields
            .held
            .extend(notes.map(|note| (field, note)));
    }

    /// Binds the class fields that have one known source. Runs after the walk,
    /// so a field may use a constant declared below its class.
    pub(crate) fn bind_class_fields(&mut self) {
        self.facts.broadcast_types = std::mem::take(&mut self.fields.broadcast_types);
        for field in std::mem::take(&mut self.fields.known) {
            self.bind_queue_value(&field.name, field.id, field.value);
            if self.flow_bindings.contains(&field.id) {
                continue;
            }
            match self.facts.queue_declarations.get(&field.id) {
                // An import this file cannot follow may not be a queue.
                None if self.fields.maybe_imported.contains(&field.id) => {
                    self.facts.class_fields.imported.insert(field.id);
                }
                None => {
                    self.facts.class_fields.unresolved.insert(field.id);
                }
                Some(LocalQueue::ImportedQueue(_)) if !field.typed => {
                    self.facts.class_fields.imported.insert(field.id);
                }
                Some(_) => {}
            }
        }
        self.facts
            .class_fields
            .unresolved
            .extend(std::mem::take(&mut self.fields.unresolved));
    }
}
