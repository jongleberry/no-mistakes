use super::Options;
use no_mistakes_postgres_sql::idents::{catalog_name_key, relation_suffix_name};
impl Options {
    pub fn record_allowed_sql_index(&self, table: &str, name: &str) -> bool {
        let identity = format!("{table}.{name}");
        let mut matched = false;
        if let Some(entries) = self.sql_allowed_index_names.get(&identity) {
            for entry in entries {
                self.mark_allowed_entry(entry);
            }
            matched = true;
        }
        let raw = relation_suffix_name(name);
        if !raw.contains(['.', '"']) && catalog_name_key(&raw) == name {
            let legacy = format!("{table}.{raw}");
            if self.allowed_indexes.contains(&legacy) {
                self.mark_allowed_entry(&legacy);
                matched = true;
            }
        }
        matched
    }

    pub fn mark_allowed_entry(&self, target: &str) {
        for (index, entry) in self.allowed_index_entries.iter().enumerate() {
            if entry == target {
                self.usage.mark(index);
            }
        }
    }
}
