//! An inline constructor identifies a stream. A factory return only identifies
//! a possible publisher until the function's export has been followed.
use super::QueueVisitor;
use crate::extract_model::ProducerBinding;
use oxc_ast::ast::Expression;
use oxc_span::GetSpan;

impl<'a> QueueVisitor<'a> {
    pub(super) fn publish_result(&mut self, value: &Expression<'a>) -> Option<ProducerBinding> {
        if let Some(id) = self
            .fields
            .field_id(value)
            .filter(|id| self.fields.publish_only.contains(id))
        {
            return Some(ProducerBinding::Local(id));
        }
        let value = self
            .fields
            .field_id(value)
            .and_then(|id| self.fields.publish_calls.get(&id).copied())
            .unwrap_or(value)
            .get_inner_expression();
        match value {
            Expression::AwaitExpression(awaited) => self.publish_result(&awaited.argument),
            Expression::NewExpression(new)
                if self.is_broadcast_constructor(&new.callee, "Broadcast") =>
            {
                let at = new.span.start;
                self.fields.claimed.insert(at);
                self.bind_queue_value("", at, value);
                Some(ProducerBinding::Local(at))
            }
            Expression::NewExpression(new) => {
                self.pending_stream("", new.span.start, new);
                self.publisher_value(new.span.start, value);
                Some(ProducerBinding::Local(new.span.start))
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

    // Export lists may precede their declarations. Only inspect module
    // statements, leaving the lexical index lazy for ordinary exports.
    pub(crate) fn publish_exports(&mut self, program: &oxc_ast::ast::Program<'_>) {
        use oxc_ast::ast::{Declaration, Statement};
        self.bind_publisher_types();
        let aliases = self.facts.default_export_alias.is_some() || !self.facts.reexports.is_empty();
        for statement in &program.body {
            let vars = match statement {
                Statement::ExportDeclaration(export) => {
                    let Declaration::VariableDeclaration(vars) = &export.declaration else {
                        continue;
                    };
                    vars
                }
                Statement::VariableDeclaration(vars) if aliases => vars,
                _ => continue,
            };
            for decl in &vars.declarations {
                for id in decl.id.get_binding_identifiers() {
                    let name = id.name.as_str();
                    if self.facts.exported_values.contains(name)
                        || self.facts.default_export_alias.as_deref() == Some(name)
                        || self.facts.reexports.iter().any(|(_, local)| local == name)
                    {
                        let at = decl.span.end.saturating_sub(1);
                        if self.fields.broadcast_types.contains(&at)
                            || self.facts.publishers.values.contains_key(&at)
                        {
                            self.facts.publishers.exports.insert(name.to_owned(), at);
                        }
                        let Some(init) = decl.init.as_ref() else {
                            continue;
                        };
                        self.export_publish_result(
                            name,
                            init,
                            decl.id.get_binding_identifier().is_none(),
                        );
                    }
                }
            }
        }
    }

    pub(crate) fn export_publish_result(
        &mut self,
        name: &str,
        value: &Expression<'_>,
        destructured: bool,
    ) {
        let at = value.span().start;
        self.note_publish_result(at, value);
        if self.facts.publish_results.contains_key(&at) {
            self.facts
                .exported_publish_results
                .insert(name.to_owned(), (at, destructured));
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
