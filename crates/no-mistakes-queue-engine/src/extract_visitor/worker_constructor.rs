use super::QueueVisitor;
use crate::class_worker::{is_processor, PROCESSOR_PACKAGE};
use crate::extract_helpers::literal_or_import;
use crate::extract_model::QueueLibrary;
use no_mistakes_ts_facts::syntax_helpers::static_property_key_name;
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectPropertyKind};

type Name = (Option<String>, Option<String>);

impl<'a> QueueVisitor<'a> {
    pub(super) fn worker_constructor_library(
        &self,
        callee: &Expression<'a>,
    ) -> Option<QueueLibrary> {
        if let Some((source, _)) = self.requires.resolve(callee) {
            return QueueLibrary::source(&source);
        }
        if let Some(source) =
            crate::extract_worker_rate_limit::namespace_worker_constructor_source(self, callee)
        {
            return QueueLibrary::source(source);
        }
        let Expression::Identifier(id) = callee.get_inner_expression() else {
            return None;
        };
        self.facts
            .imports
            .iter()
            .find(|import| {
                import.local == id.name.as_str()
                    && crate::extract_helpers::is_worker_class(&import.source, &import.imported)
            })
            .and_then(|import| QueueLibrary::source(&import.source))
    }

    /// `@Processor("q")` or `@Processor({ name: "q" })`.
    pub(super) fn decorator_queue_name(&mut self, decorator: &CallExpression<'_>) -> Name {
        let Some(first) = decorator
            .arguments
            .first()
            .and_then(Argument::as_expression)
        else {
            return (None, None);
        };
        let Expression::ObjectExpression(options) = first.get_inner_expression() else {
            return self.resolve_queue_name_expr(first);
        };
        let name = options.properties.iter().rev().find_map(|property| {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                return None;
            };
            (static_property_key_name(&property.key)? == "name").then_some(&property.value)
        });
        match name {
            Some(value) => self.resolve_queue_name_expr(value),
            None => literal_or_import(first, &self.const_strings, &self.facts.string_imports),
        }
    }

    pub(super) fn is_nest_processor(&self, callee: &Expression<'_>) -> bool {
        is_processor(
            callee,
            |name| {
                self.facts.imports.iter().any(|import| {
                    import.local == name
                        && import.imported == "Processor"
                        && import.source == PROCESSOR_PACKAGE
                })
            },
            |name| {
                self.namespace_imports
                    .get(name)
                    .is_some_and(|source| source == PROCESSOR_PACKAGE)
            },
        )
    }
}
