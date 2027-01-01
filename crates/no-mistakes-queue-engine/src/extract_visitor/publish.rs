//! An inline constructor identifies a stream. A factory return only identifies
//! a possible publisher until the function's export has been followed.
use super::QueueVisitor;
use crate::extract_model::ProducerBinding;
use oxc_ast::ast::Expression;
use oxc_span::GetSpan;

impl<'a> QueueVisitor<'a> {
    pub(super) fn publish_result(&mut self, value: &Expression<'a>) -> Option<ProducerBinding> {
        let value = self
            .fields
            .field_id(value)
            .and_then(|id| self.fields.publish_calls.get(&id).copied())
            .unwrap_or(value)
            .get_inner_expression();
        match value {
            Expression::NewExpression(new)
                if self.is_broadcast_constructor(&new.callee, "Broadcast") =>
            {
                let at = new.span.start;
                self.fields.claimed.insert(at);
                self.bind_queue_value("", at, value);
                Some(ProducerBinding::Local(at))
            }
            Expression::CallExpression(call) => {
                let at = call.span.start;
                self.note_publish_result(at, value);
                self.facts
                    .publish_results
                    .contains_key(&at)
                    .then_some(ProducerBinding::Local(at))
            }
            _ => None,
        }
    }

    // Export lists can precede the declaration. Consult the completed module
    // bindings rather than a same-named local in a nested scope.
    pub(crate) fn publish_exports(&mut self) {
        let initializers = self
            .facts
            .exported_values
            .iter()
            .chain(self.facts.default_export_alias.iter())
            .chain(self.facts.reexports.iter().map(|(_, local)| local))
            .filter_map(|name| {
                let binding = self
                    .object_bindings
                    .named(name)
                    .iter()
                    .find(|binding| binding.scope_depth == 0)?;
                let init = binding.init?;
                matches!(
                    init.get_inner_expression(),
                    Expression::CallExpression(_) | Expression::AwaitExpression(_)
                )
                .then_some((binding.name, init))
            })
            .collect::<Vec<_>>();
        for (name, init) in initializers {
            self.export_publish_result(name, init);
        }
    }

    pub(crate) fn export_publish_result(&mut self, name: &str, value: &Expression<'_>) {
        let at = value.span().start;
        self.note_publish_result(at, value);
        if self.facts.publish_results.contains_key(&at) {
            self.facts
                .exported_publish_results
                .insert(name.to_owned(), at);
        }
    }

    pub(super) fn note_publish_result(&mut self, at: u32, value: &Expression<'_>) {
        let value = match value.get_inner_expression() {
            Expression::AwaitExpression(awaited) => awaited.argument.get_inner_expression(),
            other => other,
        };
        let Expression::CallExpression(call) = value else {
            return;
        };
        let callee = call.callee.get_inner_expression();
        let import = if let Some(load) = self.requires.resolve(callee) {
            load
        } else if let Expression::Identifier(id) = callee {
            let Some(import) = self
                .facts
                .imports
                .iter()
                .find(|i| i.local == id.name.as_str())
            else {
                // Resolve module-local returns after the walk, including hoisted declarations.
                let Some(scope) = self.scoping else { return };
                let symbol = id
                    .reference_id
                    .get()
                    .and_then(|r| scope.get_reference(r).symbol_id());
                if symbol.is_some() && symbol == scope.get_root_binding(id.name) {
                    self.facts
                        .publish_results
                        .insert(at, (None, id.name.to_string()));
                }
                return;
            };
            if self.lexical_binding(&id.name, id.span.start).is_some()
                || self.queue_name_index.contains_key(id.name.as_str())
            {
                return;
            }
            (import.source.clone(), import.imported.clone())
        } else if let Some((_, source, name)) = self.namespace_member(callee) {
            (source, name)
        } else {
            return;
        };
        self.facts
            .publish_results
            .insert(at, (Some(import.0), import.1));
    }
}
