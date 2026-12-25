use super::{Bindings, Path};
use no_mistakes_ts_facts::extract::RegistryKind;
use no_mistakes_ts_facts::fx::{fx_map, fx_set};

impl<'a> Bindings<'a> {
    pub(super) fn finite_tuple(&self, file: &Path, name: &str) -> bool {
        self.finite_registry(file, name, RegistryKind::Array, true)
    }

    pub(super) fn finite_string_object(&self, file: &Path, name: &str) -> bool {
        self.finite_registry(file, name, RegistryKind::Object, false)
    }

    pub(super) fn finite_key_object(&self, file: &Path, name: &str) -> bool {
        let Some(ts) = self.facts.get_ts_facts(file) else {
            return false;
        };
        let flow = ts.value_flow;
        if !flow.identifiers.static_key_objects.contains(name) {
            return false;
        }
        let mutated = flow
            .registry_mutations
            .iter()
            .any(|mutation| !mutation.export_only && mutation.scope == 0 && mutation.name == name);
        if mutated {
            return false;
        }
        let Some(values) = self.values.get(&(file, 0, name)) else {
            return false;
        };
        matches!(
            values.as_slice(),
            [binding] if binding.immutable && binding.owner.is_none() && binding.invalidated_at.is_none()
        )
    }

    fn finite_registry(
        &self,
        file: &Path,
        name: &str,
        kind: RegistryKind,
        tuple_only: bool,
    ) -> bool {
        if tuple_only {
            return self
                .finite_tuples
                .get_or_init(|| self.collect_registries(RegistryKind::Array, true))
                .get(file)
                .is_some_and(|names| names.contains(name));
        }
        self.collect_registries(kind, false)
            .get(file)
            .is_some_and(|names| names.contains(name))
    }

    fn collect_registries(
        &self,
        kind: RegistryKind,
        tuple_only: bool,
    ) -> no_mistakes_ts_facts::fx::FxHashMap<&'a Path, no_mistakes_ts_facts::fx::FxHashSet<&'a str>>
    {
        let mut files = fx_map();
        for file in self.facts.graph_file_universe() {
            let Some(ts) = self.facts.get_ts_facts(file) else {
                continue;
            };
            let flow = ts.value_flow;
            let mutated = flow
                .registry_mutations
                .iter()
                .filter(|mutation| !mutation.export_only)
                .map(|mutation| (mutation.scope, mutation.name.as_str()))
                .collect::<no_mistakes_ts_facts::fx::FxHashSet<_>>();
            let mut names = fx_set();
            for registry in &flow.closed_string_registries {
                if registry.scope != 0
                    || (tuple_only && !registry.const_tuple)
                    || registry.kind != kind
                    || mutated.contains(&(0, registry.name.as_str()))
                {
                    continue;
                }
                let Some(values) = self.values.get(&(file, 0, registry.name.as_str())) else {
                    continue;
                };
                let [binding] = values.as_slice() else {
                    continue;
                };
                if binding.immutable
                    && binding.owner.is_none()
                    && binding.invalidated_at.is_none()
                    && binding.declared_at == registry.declared_at
                {
                    names.insert(registry.name.as_str());
                }
            }
            if !names.is_empty() {
                files.insert(file.as_path(), names);
            }
        }
        files
    }
}
