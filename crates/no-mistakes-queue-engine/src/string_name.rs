//! Queue, stream, job and subscription names are resolved at the expression
//! that reads them. The index includes later declarations and scope masks.
use crate::extract_helpers::static_string;
use crate::extract_visitor::QueueVisitor;
use no_mistakes_ts_analysis::ts_queues::object_bindings::{ObjectBinding, ObjectBindings};
use oxc_ast::ast::Expression;
use oxc_semantic::Scoping;
use std::collections::HashMap;

type Name = (Option<String>, Option<String>);

#[derive(Clone, Copy)]
pub(crate) struct Names<'v, 'a> {
    pub bindings: &'v ObjectBindings<'a>,
    pub scoping: Option<&'v Scoping>,
}

impl QueueVisitor<'_> {
    pub(crate) fn string_name(&self, expr: &Expression<'_>) -> Name {
        Names {
            bindings: &self.object_bindings,
            scoping: self.scoping,
        }
        .read(expr, &self.facts.string_imports)
    }
}

impl Names<'_, '_> {
    pub(crate) fn read(
        self,
        expr: &Expression<'_>,
        imports: &HashMap<String, (String, String)>,
    ) -> Name {
        self.resolve(expr, imports, 8).unwrap_or_default()
    }

    fn resolve(
        self,
        expr: &Expression<'_>,
        imports: &HashMap<String, (String, String)>,
        remaining: u8,
    ) -> Option<Name> {
        let expr = expr.get_inner_expression();
        let Expression::Identifier(id) = expr else {
            return Some((static_string(expr), None));
        };
        let name = id.name.as_str();
        let import = || {
            imports
                .contains_key(name)
                .then(|| (None, Some(name.to_owned())))
        };
        let binding = if let Some(scope) = self.scoping {
            let symbol = scope.get_reference(id.reference_id.get()?).symbol_id()?;
            if scope.symbol_flags(symbol).is_import() {
                return import();
            }
            let span = scope.symbol_span(symbol);
            self.bindings
                .named(name)
                .iter()
                .find(|binding| binding.binding_span == Some(span))?
        } else {
            // Queue analysis does not request semantic facts for every file.
            // Do not use lookup's declaration-order filter for closure captures.
            let Some(binding) =
                ObjectBinding::in_scope(self.bindings.named(name), name, id.span.start)
            else {
                return import();
            };
            binding
        };
        self.resolve(
            self.bindings.stable_initializer(binding)?,
            imports,
            remaining.checked_sub(1)?,
        )
    }
}
