use crate::catalog::from_state::format_relation_key;
use crate::catalog::snapshot::Snapshot;
use crate::catalog::CatalogCoverage;
use no_mistakes_postgres_sql::{
    OpaqueSchemaStatement, SchemaCoverageCategory as Category, SchemaRelation, SchemaState,
};
use std::collections::BTreeSet;

pub(super) fn opaque_in_scope(
    statement: &OpaqueSchemaStatement,
    output_schema: Option<&str>,
) -> bool {
    output_schema
        .is_none_or(|selected| statement.target.as_ref().is_none_or(|(s, _)| s == selected))
}

pub(super) fn level(categories: &BTreeSet<Category>) -> CatalogCoverage {
    if categories.len() == Category::ALL.len() {
        CatalogCoverage::Complete
    } else {
        CatalogCoverage::Partial
    }
}

pub(super) fn replay(relation: &SchemaRelation, category: Category) -> bool {
    category != Category::Rls && relation.coverage.category(category).is_proven()
}

pub(super) fn database(
    state: &SchemaState,
    sql: &Snapshot,
    observed: &Snapshot,
    scope: Option<&str>,
) -> BTreeSet<Category> {
    let mut complete = BTreeSet::from(Category::ALL);
    for table in observed.tables.values() {
        if table.columns.is_none() {
            complete.remove(&Category::Columns);
        }
        if table.row_security.is_none() {
            complete.remove(&Category::Rls);
        }
    }
    for ((schema, name), relation) in &state.relations {
        if scope.is_some_and(|scope| schema != scope)
            && sql
                .tables
                .contains_key(&format_relation_key(schema, name, sql.schema.as_deref()))
        {
            complete.retain(|category| replay(relation, *category));
        }
    }
    for statement in &state.opaque_statements {
        if opaque_in_scope(statement, sql.schema.as_deref())
            && statement
                .target
                .as_ref()
                .is_none_or(|(schema, _)| scope.is_some_and(|scope| schema != scope))
        {
            for category in &statement.categories {
                complete.remove(category);
            }
        }
    }
    complete
}
