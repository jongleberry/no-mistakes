//! What a variable or class field holds when its value is a queue.
use super::QueueVisitor;
use crate::extract_job_id;
use crate::extract_model::{LocalQueue, QueueLibrary};
use oxc_ast::ast::{Expression, NewExpression};

/// Whether the bound value may also be judged for invalid job ids.
#[derive(Clone, Copy)]
pub(super) enum Bound {
    Queue,
    Flow,
    None,
}

impl<'a> QueueVisitor<'a> {
    /// Records `declaration` as a queue or flow producer when `value` is one.
    pub(super) fn bind_queue_value(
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
                let Some(queue) = self.local_queue(id.name.as_str(), id.span.start) else {
                    return Bound::None;
                };
                let library = self
                    .lexical_binding(id.name.as_str(), id.span.start)
                    .and_then(|binding| {
                        self.facts
                            .queue_declaration_libraries
                            .get(&binding.resolve_at)
                            .copied()
                    });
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
            _ => Bound::None,
        }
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
            return Bound::None;
        }
        if let Expression::Identifier(id) = new_expr.callee.get_inner_expression() {
            let library = self
                .facts
                .imports
                .iter()
                .find(|import| {
                    import.local == id.name.as_str()
                        && matches!(import.imported.as_str(), "Queue" | "TestQueue")
                })
                .and_then(|import| QueueLibrary::source(&import.source));
            if let Some(library) = library {
                self.facts
                    .queue_declaration_libraries
                    .insert(declaration, library);
            }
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

    /// Binds the class fields that have one known source. Runs after the walk,
    /// so a field may use a constant declared below its class.
    pub(crate) fn bind_class_fields(&mut self) {
        for field in std::mem::take(&mut self.fields.known) {
            self.bind_queue_value(&field.name, field.id, field.value);
            if self.flow_bindings.contains(&field.id) {
                continue;
            }
            match self.facts.queue_declarations.get(&field.id) {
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
