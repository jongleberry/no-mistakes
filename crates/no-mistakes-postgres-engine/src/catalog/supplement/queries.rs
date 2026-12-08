use super::CatalogSupplement;
use crate::catalog::from_state::format_relation_key;
use no_mistakes_postgres_sql::{
    CategoryCoverage, OpaqueSchemaStatement, SchemaCoverageCategory, SchemaState,
};

impl CatalogSupplement {
    pub fn replay_schema(&self) -> Option<&str> {
        self.sql.schema.as_deref()
    }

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
        statement
            .categories
            .iter()
            .all(|category| self.resolves_category(statement.target.as_ref(), *category))
    }

    pub fn unresolved_statement(
        &self,
        statement: &OpaqueSchemaStatement,
    ) -> Option<OpaqueSchemaStatement> {
        let categories: Vec<_> = statement
            .categories
            .iter()
            .copied()
            .filter(|category| !self.resolves_category(statement.target.as_ref(), *category))
            .collect();
        (!categories.is_empty()).then(|| OpaqueSchemaStatement {
            categories,
            ..statement.clone()
        })
    }

    fn resolves_category(
        &self,
        target: Option<&(String, String)>,
        category: SchemaCoverageCategory,
    ) -> bool {
        match target {
            Some(target) => {
                self.resolved
                    .get(target)
                    .is_some_and(|categories| categories.contains(&category))
                    || (category == SchemaCoverageCategory::Columns
                        && self.sql.views.contains_key(&format_relation_key(
                            &target.0,
                            &target.1,
                            self.sql.schema.as_deref(),
                        )))
            }
            None => self.observed_untargeted.contains(&category),
        }
    }
}

/// Replay gaps relevant to the selected output schema, including per-relation
/// coverage poisoned by a statement that replay otherwise accepted.
pub fn replay_gaps_in_scope(
    state: &SchemaState,
    schema: Option<&str>,
) -> Vec<OpaqueSchemaStatement> {
    let mut gaps = state
        .opaque_statements
        .iter()
        .filter(|statement| statement.in_schema_scope(schema))
        .cloned()
        .collect::<Vec<_>>();
    for ((relation_schema, name), relation) in &state.relations {
        if schema.is_some_and(|selected| relation_schema != selected) {
            continue;
        }
        for category in SchemaCoverageCategory::ALL {
            if category == SchemaCoverageCategory::Columns
                && matches!(
                    relation.kind,
                    no_mistakes_postgres_sql::SchemaRelationKind::View
                        | no_mistakes_postgres_sql::SchemaRelationKind::MaterializedView
                )
                && relation
                    .view
                    .as_ref()
                    .is_some_and(|view| view.has_proven_definition())
            {
                continue;
            }
            if let CategoryCoverage::Unknown { reason, file, line } =
                relation.coverage.category(category)
            {
                let already_recorded = gaps.iter().any(|statement| {
                    statement.file == *file
                        && statement.line == *line
                        && statement.reason == *reason
                        && statement.categories.contains(&category)
                        && statement
                            .target
                            .as_ref()
                            .is_none_or(|target| target.0 == *relation_schema && target.1 == *name)
                });
                if !already_recorded {
                    gaps.push(OpaqueSchemaStatement {
                        file: file.clone(),
                        line: *line,
                        reason: reason.clone(),
                        target: Some((relation_schema.clone(), name.clone())),
                        categories: vec![category],
                    });
                }
            }
        }
    }
    gaps
}
