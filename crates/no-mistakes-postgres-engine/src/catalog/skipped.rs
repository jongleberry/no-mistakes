use super::names::normalize_table_name;
use std::collections::{BTreeMap, BTreeSet};

/// Objects or derived properties omitted by `CatalogTreatment::Skip` conflict resolution.
#[derive(Debug, Default, Clone)]
pub struct SkippedCatalogObjects {
    pub(super) tables: BTreeSet<String>,
    pub(super) proof_only_tables: BTreeSet<String>,
    pub(super) columns: BTreeMap<String, BTreeSet<String>>,
    pub(super) dropped_primary_keys: BTreeSet<String>,
    pub(super) dropped_primary_key_columns: BTreeMap<String, BTreeSet<String>>,
    pub(super) dropped_foreign_key_columns: BTreeMap<String, BTreeSet<String>>,
    pub(super) dropped_check_columns: BTreeMap<String, BTreeSet<String>>,
    pub(super) dropped_all_checks: BTreeSet<String>,
    pub(super) dropped_partitions: BTreeSet<String>,
    pub(super) views: BTreeSet<String>,
    pub(super) unresolved_relations: BTreeSet<String>,
    pub(super) functions: BTreeSet<String>,
    pub(super) enums: BTreeSet<String>,
    unique_omissions: BTreeMap<String, Option<String>>,
}

impl SkippedCatalogObjects {
    fn index_omissions<'a>(&mut self, retained_names: impl Iterator<Item = &'a String>) {
        if self.tables.is_empty() && self.views.is_empty() {
            return;
        }
        let mut names = BTreeMap::new();
        for key in self.relation_names() {
            let (_, bare) = super::names::split_key(key);
            names
                .entry(bare)
                .and_modify(|value| *value = None)
                .or_insert_with(|| Some(key.clone()));
        }
        for key in retained_names {
            if !self.proof_only_tables.contains(key) {
                names.remove(&super::names::split_key(key).1);
            }
        }
        self.unique_omissions = names;
    }

    pub fn is_empty(&self) -> bool {
        self.tables.is_empty()
            && self.columns.is_empty()
            && self.views.is_empty()
            && self.unresolved_relations.is_empty()
            && self.functions.is_empty()
            && self.enums.is_empty()
    }

    pub(super) fn relation_names(&self) -> impl Iterator<Item = &String> {
        self.tables
            .iter()
            .chain(&self.views)
            .chain(&self.unresolved_relations)
    }

    pub fn omits_tables(&self) -> bool {
        !self.tables.is_empty()
    }

    pub fn omits_columns(&self) -> bool {
        !self.columns.is_empty()
    }

    pub fn omits_functions(&self) -> bool {
        !self.functions.is_empty()
    }

    pub fn has_column(&self, table: &str, column: &str) -> bool {
        self.columns(table)
            .is_some_and(|columns| columns.contains(column))
    }

    pub fn columns(&self, table: &str) -> Option<&BTreeSet<String>> {
        self.columns.get(&normalize_table_name(table))
    }

    pub fn dropped_primary_key(&self, table: &str) -> bool {
        self.dropped_primary_keys
            .contains(&normalize_table_name(table))
    }

    pub fn dropped_primary_key_column(&self, table: &str, column: &str) -> bool {
        self.dropped_primary_key_columns
            .get(&normalize_table_name(table))
            .is_some_and(|columns| columns.contains(column))
    }

    pub fn dropped_foreign_key(&self, table: &str, column: &str) -> bool {
        self.dropped_foreign_key_columns
            .get(&normalize_table_name(table))
            .is_some_and(|columns| columns.contains(column))
    }

    pub fn dropped_check_for_column(&self, table: &str, column: &str) -> bool {
        let key = normalize_table_name(table);
        self.dropped_all_checks.contains(&key)
            || self
                .dropped_check_columns
                .get(&key)
                .is_some_and(|columns| columns.contains(column))
    }

    pub fn dropped_partition(&self, table: &str) -> bool {
        self.dropped_partitions
            .contains(&normalize_table_name(table))
    }
}

impl super::SchemaCatalog {
    pub(super) fn is_proof_only_table(&self, name: &str) -> bool {
        !self.skipped.proof_only_tables.is_empty()
            && self
                .skipped
                .proof_only_tables
                .contains(&normalize_table_name(name))
    }

    pub(super) fn set_skipped_objects(&mut self, mut skipped: SkippedCatalogObjects) {
        skipped.index_omissions(self.model_tables.keys().chain(self.views.keys()));
        self.skipped = skipped;
    }

    /// Whether a name identifies exactly one omitted table in a scoped catalog.
    pub fn resolves_to_skipped_table(&self, name: &str) -> bool {
        self.resolves_to_omission(name, &self.skipped.tables)
    }

    /// Whether a name identifies exactly one omitted view in a scoped catalog.
    pub fn resolves_to_skipped_view(&self, name: &str) -> bool {
        self.resolves_to_omission(name, &self.skipped.views)
    }

    fn resolves_to_omission(&self, name: &str, omissions: &BTreeSet<String>) -> bool {
        if omissions.is_empty() {
            return false;
        }
        let (qualifier, bare) = super::names::split_name(name);
        if let Some(qualifier) = qualifier {
            if let Some(schema) = &self.schema {
                return qualifier == *schema
                    && omissions.contains(&normalize_table_name(
                        &no_mistakes_postgres_sql::idents::pg_quote_ident(&bare),
                    ));
            }
            return omissions.contains(&normalize_table_name(name));
        }
        self.skipped
            .unique_omissions
            .get(&bare)
            .and_then(Option::as_ref)
            .is_some_and(|key| omissions.contains(key))
    }

    pub fn has_skipped_table(&self, name: &str) -> bool {
        self.has_matching_omission(name, self.skipped.tables.iter())
    }

    pub(super) fn has_skipped_relation(&self, name: &str) -> bool {
        self.has_matching_omission(name, self.skipped.relation_names())
    }

    fn has_matching_omission<'a>(
        &self,
        name: &str,
        mut omissions: impl Iterator<Item = &'a String>,
    ) -> bool {
        let (qualifier, bare) = super::names::split_name(name);
        if qualifier.is_none() && self.relation(name).is_some() {
            return false;
        }
        omissions.any(|key| {
            let (key_schema, key_bare) = super::names::split_key(key);
            key_bare == bare
                && match qualifier.as_deref() {
                    Some(q) => key_schema.as_deref().or(self.schema.as_deref()) == Some(q),
                    None => true,
                }
        })
    }
}

#[cfg(test)]
mod tests;
