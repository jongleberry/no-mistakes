use super::CompiledOptions;
use no_mistakes_postgres_sql::idents::{catalog_name_key, relation_suffix_name};
use std::collections::BTreeSet;

impl CompiledOptions {
    pub(super) fn record_allowed_sql_index(
        &self,
        table: &str,
        name: &str,
        used: &mut BTreeSet<String>,
    ) -> bool {
        let identity = format!("{table}.{name}");
        let mut matched = false;
        if let Some(entries) = self.sql_allowed_index_names.get(&identity) {
            used.extend(entries.iter().cloned());
            matched = true;
        }
        let raw = relation_suffix_name(name);
        if !raw.contains(['.', '"']) && catalog_name_key(&raw) == name {
            let legacy = format!("{table}.{raw}");
            if self.allowed_indexes.contains(&legacy) {
                used.insert(legacy);
                matched = true;
            }
        }
        matched
    }
}
