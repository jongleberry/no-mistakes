//! Ordered search-path resolution from explicitly requested catalog inventory.
use super::SchemaCatalog;
use no_mistakes_postgres_sql::decoded_parts;

pub use no_mistakes_postgres_sql::SearchPathResolution;

impl no_mistakes_postgres_sql::CatalogLifecycleLookup for SchemaCatalog {
    fn current_database(&self) -> Option<&str> {
        SchemaCatalog::current_database(self)
    }

    fn resolve_before_temp(&self, earlier: &[String], name: &str) -> SearchPathResolution {
        SchemaCatalog::resolve_before_temp(self, earlier, name)
    }

    fn scalar_function_names(&self) -> std::sync::Arc<std::collections::BTreeSet<Vec<String>>> {
        SchemaCatalog::scalar_function_names(self)
    }
}

impl SchemaCatalog {
    /// Only explicit null evidence proves a schema can be skipped.
    pub(crate) fn creation_schema<'a>(&self, path: &'a [String]) -> Option<&'a str> {
        let schema = path
            .iter()
            .find(|schema| !matches!(self.search_path_evidence.get(*schema), Some(None)))?;
        self.has_schema_inventory(schema).then_some(schema.as_str())
    }

    pub(crate) fn has_schema_inventory(&self, schema: &str) -> bool {
        self.search_path_evidence
            .get(schema)
            .is_some_and(Option::is_some)
    }

    pub fn resolve_before_temp(&self, earlier: &[String], name: &str) -> SearchPathResolution {
        let bare = decoded_parts(name).last().cloned().unwrap_or_default();
        for schema in earlier {
            if schema == "$user" {
                return SearchPathResolution::Unknown;
            }
            let Some(relations) = self.search_path_evidence.get(schema) else {
                return SearchPathResolution::Unknown;
            };
            if relations
                .as_ref()
                .is_some_and(|relations| relations.contains(&bare))
            {
                return SearchPathResolution::Physical(schema.clone());
            }
        }
        SearchPathResolution::Temporary
    }
    /// Whether explicit evidence proves an earlier search-path entry or pg_temp hides the
    /// selected catalog relation. Unknown entries preserve the conservative catalog check.
    pub fn hides_selected_relation(&self, earlier: &[String], name: &str) -> bool {
        let bare = super::decoded_parts(name)
            .last()
            .cloned()
            .unwrap_or_default();
        for schema in earlier {
            if schema == "$user" {
                return false;
            }
            let Some(relations) = self.search_path_evidence.get(schema) else {
                return false;
            };
            if let Some(relations) = relations {
                if relations.contains(&bare) {
                    return self.schema.as_deref() != Some(schema) || self.relation(name).is_none();
                }
            }
        }
        true
    }
}
