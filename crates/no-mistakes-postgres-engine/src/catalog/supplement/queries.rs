use super::CatalogSupplement;
use crate::catalog::from_state::format_relation_key;
use no_mistakes_postgres_sql::{OpaqueSchemaStatement, SchemaCoverageCategory};

impl CatalogSupplement {
    pub fn has_complete_category(&self, category: SchemaCoverageCategory) -> bool {
        self.complete_categories.contains(&category)
    }

    pub fn has_complete_observed_category(&self, category: SchemaCoverageCategory) -> bool {
        self.observed_complete_categories.contains(&category)
    }

    pub fn has_complete_skip_category(&self, category: SchemaCoverageCategory) -> bool {
        self.skip_complete_categories.contains(&category)
    }

    pub fn has_complete_database_category(&self, category: SchemaCoverageCategory) -> bool {
        self.database_complete_categories.contains(&category)
    }

    pub fn has_complete_database_index_state(&self) -> bool {
        self.sql
            .tables
            .keys()
            .all(|key| self.database_index_tables.contains(key))
    }

    pub fn has_complete_observed_index_state(&self) -> bool {
        self.sql.tables.keys().all(|key| {
            self.uncatalogued_tables.contains(key) || self.database_index_tables.contains(key)
        })
    }

    pub fn has_complete_skip_index_state(&self) -> bool {
        self.sql.tables.keys().all(|key| {
            self.skipped_objects.contains_table(key) || self.database_index_tables.contains(key)
        })
    }

    pub fn has_complete_database_projection_index_state(&self) -> bool {
        self.complete_database_projection_index_state
    }

    pub fn has_database_index_state(&self, relation: &str) -> bool {
        let (schema, name) = super::super::names::split_name(relation);
        if let (Some(requested), Some(scope)) = (&schema, &self.sql.schema) {
            if requested != scope {
                return false;
            }
        }
        let key = schema.as_deref().map_or_else(
            || relation.to_owned(),
            |schema| format_relation_key(schema, &name, self.sql.schema.as_deref()),
        );
        self.database_index_tables.contains(&key)
    }

    pub fn resolves_statement(&self, statement: &OpaqueSchemaStatement) -> bool {
        let covered = self.covered_categories(statement.target.as_ref());
        match covered {
            Some(covered) => statement
                .categories
                .iter()
                .all(|category| covered.contains(category)),
            None => false,
        }
    }

    /// Whether the saved catalog carries a final definition for exactly this
    /// routine: scoped evidence never covers replacements outside its schema,
    /// and a catalogued definition is the final state the migration replay
    /// could not prove. Canonical keys match directly; anything else stays
    /// unresolved rather than guessing at type spellings.
    pub fn covers_routine(&self, key: &no_mistakes_postgres_sql::SchemaFunctionKey) -> bool {
        if self
            .sql
            .schema
            .as_deref()
            .is_some_and(|scope| scope != key.schema)
        {
            return false;
        }
        let identity = super::objects::migration_identity_key(key, self.sql.schema.as_deref());
        if self.sql.functions.contains_key(&identity) {
            return true;
        }
        // The catalog generator spells identity arguments with declared
        // names (`stock_limit(max_items integer)`) while replay keys carry
        // types only. Match through the canonical index and accept a match
        // only when exactly one catalogued routine carries the identity.
        let matches = self.canonical_functions.get(&identity);
        matches.is_some_and(|keys| keys.len() == 1)
    }

    pub fn resolves_category(
        &self,
        target: Option<&(String, String)>,
        category: SchemaCoverageCategory,
    ) -> bool {
        self.covered_categories(target)
            .is_some_and(|covered| covered.contains(&category))
    }

    fn covered_categories(
        &self,
        target: Option<&(String, String)>,
    ) -> Option<&std::collections::BTreeSet<SchemaCoverageCategory>> {
        match target {
            Some(target) => self.resolved.get(target),
            None => Some(&self.observed_untargeted),
        }
    }
}
