use super::{Bindings, Path};
use no_mistakes_ts_facts::extract::ValueBinding;

impl Bindings<'_> {
    /// Whether `binding` still holds its initializer wherever it is read: a
    /// `const`, or a `let` that no statement writes again.
    pub fn keeps_value(&self, file: &Path, binding: &ValueBinding) -> bool {
        binding.immutable
            || self.facts.get_ts_facts(file).is_some_and(|ts| {
                ts.value_flow.identifier_locals.iter().any(|local| {
                    local.declared_at == binding.declared_at
                        && local.scope == binding.scope
                        && local.name == binding.name
                })
            })
    }

    /// Adds the locals that only the identifier rule reads as bound.
    pub(super) fn add_identifier_locals(&mut self) {
        let facts = self.facts;
        for file in facts.graph_file_universe() {
            let Some(ts) = facts.get_ts_facts(file) else {
                continue;
            };
            for local in &ts.value_flow.identifier_locals {
                self.values
                    .entry((file, local.scope, &local.name))
                    .or_default()
                    .push(local);
            }
        }
        // Stable: a local wins over the opaque binding of the same declaration.
        for values in self.values.values_mut() {
            values.sort_by_key(|binding| binding.declared_at);
        }
    }
}
