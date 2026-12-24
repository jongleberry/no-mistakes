//! Which processors modules a worker's handler uses.

use crate::fx::FxHashSet;
use handler_index::HandlerIndex;
use oxc_ast::ast::{Argument, BindingIdentifier, NewExpression, Program};
use oxc_semantic::Scoping;
use oxc_span::GetSpan;
use std::cell::OnceCell;

#[path = "handler_index.rs"]
mod handler_index;

/// The namespace imports of a file that are named like a processors module, in
/// source order.
#[derive(Default)]
pub(super) struct ProcessorImports<'p> {
    imports: Vec<(&'p BindingIdentifier<'p>, String)>,
    index: OnceCell<HandlerIndex>,
}

impl<'p> ProcessorImports<'p> {
    pub(super) fn add(&mut self, local: &'p BindingIdentifier<'p>, specifier: &str) {
        let name = specifier.rsplit('/').next().unwrap_or("");
        if name.starts_with("processors") {
            self.imports.push((local, specifier.to_string()));
        }
    }

    /// The modules to link `worker` to: those its handler refers to, or every
    /// one of the file when the handler does not show which.
    pub(super) fn linked<'s>(
        &self,
        worker: &NewExpression,
        program: &Program<'p>,
        scoping: impl FnOnce() -> &'s Scoping,
    ) -> Vec<String> {
        let mut every: Vec<String> = Vec::new();
        for (_, specifier) in &self.imports {
            if !every.contains(specifier) {
                every.push(specifier.clone());
            }
        }
        // With one module there is nothing to choose between.
        if every.len() <= 1 {
            return every;
        }
        let handler = match worker.arguments.as_slice() {
            [first, handler, ..] if !first.is_spread() && !handler.is_spread() => handler,
            _ => return every,
        };
        let used = self.used_specifiers(handler, program, scoping());
        if used.is_empty() {
            return every;
        }
        every.retain(|specifier| used.contains(specifier.as_str()));
        every
    }

    fn used_specifiers(
        &self,
        handler: &Argument,
        program: &Program<'p>,
        scoping: &Scoping,
    ) -> FxHashSet<&str> {
        let index = self
            .index
            .get_or_init(|| HandlerIndex::build(program, scoping));
        let symbols = self.imports.iter();
        let symbols: FxHashSet<_> = symbols.filter_map(|(id, _)| id.symbol_id.get()).collect();
        let Some(used) = index.reached(handler.span(), &symbols, scoping) else {
            return FxHashSet::default();
        };
        let imports = self.imports.iter();
        imports
            .filter(|(id, _)| id.symbol_id.get().is_some_and(|s| used.contains(&s)))
            .map(|(_, specifier)| specifier.as_str())
            .collect()
    }
}
