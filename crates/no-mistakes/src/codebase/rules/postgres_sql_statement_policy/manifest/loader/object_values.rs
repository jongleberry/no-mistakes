use super::super::derive_support::ConstInit;
use super::super::facts::{Export, Facts};
use super::super::object_values::{ObjectSpec, ObjectTarget, ObjectValue, ObjectValuesCall};
use super::Loader;
use anyhow::Result;
use no_mistakes_ts_facts::derived_arrays::Val;
use std::path::Path;

struct Owner<'a> {
    path: &'a Path,
    file: &'a str,
    binding: &'a str,
    facts: &'a Facts,
    is_object: bool,
}

impl Loader<'_> {
    fn fail_owner(&self, owner: &Owner<'_>, reason: &str) -> anyhow::Error {
        if owner.is_object {
            self.fail_kind(owner.binding, owner.file, "object of string arrays", reason)
        } else {
            self.fail(owner.binding, owner.file, reason)
        }
    }

    fn fail_object(&self, binding: &str, file: &str, reason: &str) -> anyhow::Error {
        self.fail_kind(binding, file, "object of string arrays", reason)
    }

    pub(super) fn object_values_flat(
        &mut self,
        path: &Path,
        file: &str,
        binding: &str,
        facts: &Facts,
        call: ObjectValuesCall,
    ) -> Result<Vec<Val>> {
        if facts.mutated_globals.contains("Object") || facts.mutated_globals.contains("Array") {
            return Err(self.fail(
                binding,
                file,
                "`Object` or `Array` is modified in this module, so `Object.values(...).flat()` is not the global method",
            ));
        }
        let owner = Owner { path, file, binding, facts, is_object: false };
        let ids = match call {
            ObjectValuesCall::Invalid(reason) => return Err(self.fail(binding, file, &reason)),
            ObjectValuesCall::Valid(ObjectTarget::Binding(target)) => {
                self.resolve_object_binding(&owner, &target)?
            }
            ObjectValuesCall::Valid(ObjectTarget::Inline(spec)) => {
                self.resolve_object_spec(&owner, spec)?
            }
        };
        Ok(ids.into_iter().map(Val::Str).collect())
    }

    fn resolve_object_binding(&mut self, owner: &Owner<'_>, target: &str) -> Result<Vec<String>> {
        if owner.facts.consts.contains_key(target) {
            return self.local_object_values(owner.path, owner.file, target);
        }
        let Some((specifier, imported)) = owner.facts.imports.get(target) else {
            let reason = format!(
                "`Object.values({target}).flat()` references `{target}`, which is not a const or an import"
            );
            return Err(self.fail_owner(owner, &reason));
        };
        if owner.facts.mutated.contains(target) {
            return Err(self.fail_object(target, owner.file, "it is changed after its declaration"));
        }
        let Some((resolved, display)) = self.resolve_import(owner.path, specifier) else {
            let reason = format!(
                "`Object.values({target}).flat()` references `{target}` from `{specifier}`, which does not resolve"
            );
            return Err(self.fail_owner(owner, &reason));
        };
        self.exported_object_values(&resolved, &display, imported)
    }

    fn exported_object_values(
        &mut self,
        path: &Path,
        file: &str,
        binding: &str,
    ) -> Result<Vec<String>> {
        let facts = self.facts(path, file)?;
        match facts.exports.get(binding) {
            Some(Export::Local(local)) => self.local_object_values(path, file, local),
            Some(Export::Reexport) => Err(self.fail_object(
                binding,
                file,
                "a re-export is not followed; point at the module that declares the object",
            )),
            None => Err(self.fail_object(binding, file, "it is not exported by this file")),
        }
    }

    fn local_object_values(&mut self, path: &Path, file: &str, name: &str) -> Result<Vec<String>> {
        let key = (path.to_path_buf(), name.to_string());
        if let Some(ids) = self.done_objects.get(&key) {
            return Ok(ids.clone());
        }
        if self.stack.contains(&key) {
            return Err(self.fail_object(
                name,
                file,
                "it references itself through a cycle of bindings",
            ));
        }
        let facts = self.facts(path, file)?;
        if facts.mutated.contains(name) {
            return Err(self.fail_object(name, file, "it is changed after its declaration"));
        }
        let Some(init) = facts.consts.get(name).cloned() else {
            return Err(self.fail_object(name, file, "it is not a const declared in this file"));
        };
        let owner = Owner { path, file, binding: name, facts: &facts, is_object: true };
        self.stack.push(key.clone());
        let result = match init {
            ConstInit::Object(spec) => self.resolve_object_spec(&owner, spec),
            ConstInit::Alias(target) => self.resolve_object_binding(&owner, &target),
            _ => Err(self.fail_object(
                name,
                file,
                "it must be an object literal whose values are static arrays of string literals",
            )),
        };
        self.stack.pop();
        let ids = result?;
        self.done_objects.insert(key, ids.clone());
        Ok(ids)
    }

    fn resolve_object_spec(&mut self, owner: &Owner<'_>, spec: ObjectSpec) -> Result<Vec<String>> {
        let ObjectSpec::Valid(entries) = spec else {
            let ObjectSpec::Invalid(reason) = spec else { unreachable!() };
            return Err(self.fail_owner(owner, &reason));
        };
        let mut ids = Vec::new();
        for entry in entries {
            let (values, label) = match entry.value {
                ObjectValue::Invalid(reason) => return Err(self.fail_owner(owner, &reason)),
                ObjectValue::Items(items) => {
                    let values =
                        self.resolve_items(owner.path, owner.file, owner.binding, owner.facts, items)?;
                    (values, format!("property `{}`", entry.key))
                }
                ObjectValue::Binding(target) => {
                    let values = self.property_array_values(owner, &entry.key, &target)?;
                    (values, format!("property `{}` (`{target}`)", entry.key))
                }
            };
            for value in values {
                match value {
                    Val::Str(id) => ids.push(id),
                    _ => {
                        let reason = format!("{label} is not a static array of string literals");
                        return Err(self.fail_owner(owner, &reason));
                    }
                }
            }
        }
        Ok(ids)
    }

    fn property_array_values(
        &mut self,
        owner: &Owner<'_>,
        key: &str,
        target: &str,
    ) -> Result<Vec<Val>> {
        if owner.facts.consts.contains_key(target) {
            return self.local_values(owner.path, owner.file, target);
        }
        let Some((specifier, imported)) = owner.facts.imports.get(target) else {
            let reason = format!(
                "property `{key}` references `{target}`, which is not a const or an import"
            );
            return Err(self.fail_owner(owner, &reason));
        };
        if owner.facts.mutated.contains(target) {
            return Err(self.fail(target, owner.file, "it is changed after its declaration"));
        }
        let Some((resolved, display)) = self.resolve_import(owner.path, specifier) else {
            let reason = format!(
                "property `{key}` references `{target}` from `{specifier}`, which does not resolve"
            );
            return Err(self.fail_owner(owner, &reason));
        };
        self.exported_values(&resolved, &display, imported)
    }
}
