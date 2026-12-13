use super::{coverage, CatalogSupplement};
use crate::catalog::from_state::format_relation_key;
use crate::catalog::snapshot::{Snapshot, SnapshotTable};
use no_mistakes_postgres_sql::{
    OpaqueSchemaStatement, SchemaCoverageCategory as Category, SchemaRelation, SchemaState,
};
use std::collections::BTreeSet;

pub(super) struct SupplementCoverage {
    pub(super) complete: BTreeSet<Category>,
    pub(super) observed_complete: BTreeSet<Category>,
    pub(super) skip_complete: BTreeSet<Category>,
    pub(super) uncatalogued_tables: BTreeSet<String>,
    pub(super) observed_untargeted: BTreeSet<Category>,
}

impl SupplementCoverage {
    pub(super) fn new(observed: &Snapshot, replay_schema: Option<&str>) -> Self {
        Self {
            complete: BTreeSet::from(Category::ALL),
            observed_complete: BTreeSet::from(Category::ALL),
            skip_complete: BTreeSet::from(Category::ALL),
            uncatalogued_tables: BTreeSet::new(),
            observed_untargeted: coverage::observed_untargeted(observed, replay_schema),
        }
    }

    pub(super) fn record_out_of_scope(&mut self, relation: &SchemaRelation) {
        self.observed_complete
            .retain(|category| relation.coverage.category(*category).is_proven());
        self.skip_complete
            .retain(|category| relation.coverage.category(*category).is_proven());
    }

    pub(super) fn record_in_scope(
        &mut self,
        key: &str,
        relation: &SchemaRelation,
        observed: bool,
        available: &BTreeSet<Category>,
        has_table_skip: bool,
    ) {
        if observed {
            self.complete
                .retain(|category| available.contains(category));
            self.observed_complete
                .retain(|category| available.contains(category));
            if !has_table_skip {
                self.skip_complete
                    .retain(|category| available.contains(category));
            }
            return;
        }
        self.record_uncatalogued(key);
        self.complete
            .retain(|category| coverage::replay(relation, *category));
    }

    // Migration-only views are excluded from the observed fallback like tables.
    // View output coverage is checked through the selected definition.
    pub(super) fn record_uncatalogued(&mut self, key: &str) {
        self.observed_untargeted.clear();
        self.uncatalogued_tables.insert(key.to_string());
    }

    pub(super) fn record_catalog_only(&mut self, table: &SnapshotTable) {
        if table.columns.is_none() {
            self.remove_from_all(Category::Columns);
            self.remove_from_all(Category::ColumnComments);
        }
        if table.row_security.is_none() {
            self.remove_from_all(Category::Rls);
        }
    }

    fn remove_from_all(&mut self, category: Category) {
        for set in [
            &mut self.complete,
            &mut self.observed_complete,
            &mut self.skip_complete,
        ] {
            set.remove(&category);
        }
    }

    pub(super) fn finish_opaque(
        state: &SchemaState,
        supplement: &mut CatalogSupplement,
        sql_schema: Option<&str>,
    ) {
        for statement in &state.opaque_statements {
            if !coverage::opaque_in_scope(state, statement, sql_schema) {
                continue;
            }
            if !supplement.resolves_statement(statement) {
                remove_categories(&mut supplement.complete_categories, statement);
            }
            if !resolves_with_excluded(statement, supplement, sql_schema, |key| {
                supplement.uncatalogued_tables.contains(key)
            }) {
                remove_categories(&mut supplement.observed_complete_categories, statement);
            }
            if !resolves_with_excluded(statement, supplement, sql_schema, |key| {
                supplement.skipped_objects.contains_relation(key)
            }) {
                remove_categories(&mut supplement.skip_complete_categories, statement);
            }
        }
    }
}

fn resolves_with_excluded(
    statement: &OpaqueSchemaStatement,
    supplement: &CatalogSupplement,
    sql_schema: Option<&str>,
    is_excluded: impl FnOnce(&str) -> bool,
) -> bool {
    match &statement.target {
        Some((schema, name)) => {
            is_excluded(&format_relation_key(schema, name, sql_schema))
                || supplement.resolves_statement(statement)
        }
        None => supplement.resolves_statement(statement),
    }
}

fn remove_categories(target: &mut BTreeSet<Category>, statement: &OpaqueSchemaStatement) {
    for category in &statement.categories {
        target.remove(category);
    }
}
