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
        match &statement.target {
            Some(target) => self.resolved.get(target).is_some_and(|categories| {
                statement
                    .categories
                    .iter()
                    .all(|category| categories.contains(category))
            }),
            None => statement
                .categories
                .iter()
                .all(|category| self.observed_untargeted.contains(category)),
        }
    }
}
