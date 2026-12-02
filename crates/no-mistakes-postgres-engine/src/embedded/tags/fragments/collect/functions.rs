use super::{Collector, Key};
use oxc_ast::ast::Function;

impl Collector<'_> {
    pub(super) fn function_key(&mut self, function: &Function<'_>) -> Option<Key> {
        if function.r#async || function.generator {
            return None;
        }
        let assigned = self.helper_names.get(&function.span.start).cloned();
        let Some(id) = &function.id else {
            return assigned.map(|binding| (true, binding));
        };
        let own = (true, self.bindings.declaration(id.span.start));
        if let Some(binding) = assigned {
            self.dependents
                .entry(own.clone())
                .or_default()
                .push((true, binding));
        }
        Some(own)
    }
}
