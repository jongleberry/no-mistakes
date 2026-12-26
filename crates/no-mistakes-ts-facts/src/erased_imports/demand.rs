use super::{Candidates, EmitOptions};

impl Candidates {
    /// An exported alias may name either a value or a type. Only the
    /// declaration's symbol can tell whether TypeScript emits the export.
    pub fn exported_alias(&self, specifier: &str) -> bool {
        self.exported_aliases.contains(specifier)
    }

    pub fn erased(&self, specifier: &str, emit: &EmitOptions) -> bool {
        if emit.verbatim == Some(true) {
            return false;
        }
        let mut overridden;
        let emit = if let Some(pragmas) = &self.implicit.pragmas {
            overridden = emit.clone();
            overridden.overlay((**pragmas).clone());
            &overridden
        } else {
            emit
        };
        self.modules.get(specifier).is_some_and(|names| {
            names.iter().all(|name| {
                !(self.implicit.jsx && emit.factory_uses(name, self.implicit.fragment)
                    || emit.metadata() && self.implicit.metadata.contains(name, emit))
            })
        })
    }
}
