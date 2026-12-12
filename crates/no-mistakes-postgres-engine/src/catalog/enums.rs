//! Enum identity follows the catalog's schema-aware relation matching semantics.
use super::enum_types::type_spelling_is_builtin;
use super::{names, CatalogEnum, SchemaCatalog};
use std::collections::BTreeMap;

type EnumIdentity = (Option<String>, String);

#[derive(Debug, Default)]
pub(super) struct EnumIndex {
    exact: BTreeMap<EnumIdentity, IndexedEnum>,
    local: BTreeMap<String, Option<String>>,
}

#[derive(Debug)]
struct IndexedEnum {
    first_key: String,
    ambiguous: bool,
}

impl EnumIndex {
    fn build(catalog: &SchemaCatalog) -> Self {
        let mut index = Self::default();
        for key in catalog.enums.keys() {
            let (owner, bare) = names::split_key(key);
            let is_local = catalog
                .schema
                .as_deref()
                .is_none_or(|schema| owner.as_deref().is_none_or(|owner| owner == schema));
            if is_local {
                index
                    .local
                    .entry(bare.clone())
                    .and_modify(|entry| *entry = None)
                    .or_insert_with(|| Some(key.clone()));
            }
            index
                .exact
                .entry((owner, bare))
                .and_modify(|entry| entry.ambiguous = true)
                .or_insert_with(|| IndexedEnum {
                    first_key: key.clone(),
                    ambiguous: false,
                });
        }
        index
    }

    fn key(
        &self,
        identity: EnumIdentity,
        schema: Option<&str>,
        strict_qualified: bool,
    ) -> Option<&str> {
        if let Some(entry) = self.exact.get(&identity) {
            return Some(&entry.first_key);
        }
        let (owner, bare) = identity;
        match owner {
            Some(owner) if schema.is_some_and(|schema| schema != owner) => None,
            Some(_) if strict_qualified && schema.is_none() => None,
            Some(_) => self
                .exact
                .get(&(None, bare))
                .filter(|entry| !entry.ambiguous)
                .map(|entry| entry.first_key.as_str()),
            None => self.local.get(&bare)?.as_deref(),
        }
    }
}

impl SchemaCatalog {
    /// Enums owned by the selected schema, excluding external enum types retained only for
    /// classifying columns that directly use them.
    pub fn schema_enums(&self) -> impl Iterator<Item = &CatalogEnum> {
        self.enums.values().filter(|enum_type| {
            let Some(schema) = self.schema.as_deref() else {
                return true;
            };
            let parts = names::decoded_parts(&enum_type.name);
            parts.len() == 1 || parts[..parts.len() - 1].join(".") == schema
        })
    }

    pub fn enum_type(&self, name: &str) -> Option<&CatalogEnum> {
        self.enum_type_with_strictness(name, false)
    }

    /// Like `enum_type`, except that a qualified spelling may use a bare catalog key only when
    /// the selected schema proves that owner. Exact qualified catalog keys still match directly.
    pub fn enum_type_strict(&self, name: &str) -> Option<&CatalogEnum> {
        self.enum_type_with_strictness(name, true)
    }

    fn enum_type_with_strictness(
        &self,
        name: &str,
        strict_qualified: bool,
    ) -> Option<&CatalogEnum> {
        if type_spelling_is_builtin(name) {
            return None;
        }
        let index = self
            .projections()
            .enum_index
            .get_or_init(|| EnumIndex::build(self));
        self.enums.get(index.key(
            names::split_name(name),
            self.schema.as_deref(),
            strict_qualified,
        )?)
    }
}

#[cfg(test)]
mod tests;
