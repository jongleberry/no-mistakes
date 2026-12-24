use super::super::syntax::{Binding, ScopedPath};
use super::{Module, Modules};

impl<'a> Modules<'a> {
    pub(in super::super) fn binding(
        &self,
        module: &Module<'a>,
        name: &str,
    ) -> Option<Option<&'a ScopedPath>> {
        let (_, parsed) = self.inventory.get(module.file)?;
        unique_binding(parsed.bindings.iter(), &module.inline, name)
    }

    /// Every import of `name`, including conditional ones that rival each other.
    pub(in super::super) fn bindings_named<'s>(
        &'s self,
        module: &'s Module<'a>,
        name: &'s str,
    ) -> impl Iterator<Item = &'a ScopedPath> + 's {
        self.inventory
            .get(module.file)
            .into_iter()
            .flat_map(|(_, parsed)| parsed.bindings.iter())
            .filter(move |b| b.name == name && b.path.scope == module.inline)
            .map(|b| &b.path)
    }

    pub(in super::super) fn extern_alias(
        &self,
        root: &Module<'a>,
        name: &str,
    ) -> Option<Option<&'a ScopedPath>> {
        let (_, parsed) = self.inventory.get(root.file)?;
        let externs = parsed
            .bindings
            .iter()
            .filter(|binding| binding.path.import.is_none());
        unique_binding(externs, &root.inline, name)
    }

    pub(in super::super) fn block_binding(
        &self,
        module: &Module<'a>,
        mut block: Option<usize>,
        name: &str,
    ) -> Option<Option<&'a ScopedPath>> {
        let (_, parsed) = self.inventory.get(module.file)?;
        while let Some(index) = block {
            let scope = &parsed.blocks[index];
            if declares_type(&scope.type_names, &module.inline, name) {
                return Some(None);
            }
            if let Some(binding) = unique_binding(scope.bindings.iter(), &module.inline, name) {
                return Some(binding);
            }
            block = scope.parent;
        }
        None
    }

    pub(in super::super) fn declares_type(&self, module: &Module<'a>, name: &str) -> bool {
        self.inventory
            .get(module.file)
            .is_some_and(|(_, parsed)| declares_type(&parsed.types, &module.inline, name))
    }
}

fn declares_type(types: &[(Vec<String>, String)], scope: &[String], name: &str) -> bool {
    types
        .iter()
        .any(|(owner, candidate)| *owner == scope && candidate == name)
}

fn unique_binding<'a>(
    bindings: impl Iterator<Item = &'a Binding>,
    scope: &[String],
    name: &str,
) -> Option<Option<&'a ScopedPath>> {
    let mut matches =
        bindings.filter(|binding| binding.name == name && binding.path.scope == scope);
    let first = matches.next()?;
    Some(matches.next().is_none().then_some(&first.path))
}
