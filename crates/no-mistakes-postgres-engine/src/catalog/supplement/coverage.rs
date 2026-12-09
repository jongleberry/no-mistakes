use crate::catalog::from_state::{format_relation_key, snapshot_from_state};
use crate::catalog::names::split_name;
use crate::catalog::snapshot::{Snapshot, SnapshotIndex};
use crate::catalog::CatalogCoverage;
use no_mistakes_postgres_sql::{
    OpaqueSchemaStatement, SchemaCoverageCategory as Category, SchemaRelation, SchemaState,
};
use std::collections::{BTreeMap, BTreeSet};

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

pub(super) struct ObservedCoverage {
    pub(super) missing_columns: bool,
    pub(super) missing_rls: bool,
    pub(super) relations: BTreeSet<String>,
}

impl ObservedCoverage {
    pub(super) fn from_snapshot(observed: &Snapshot) -> Self {
        Self {
            missing_columns: observed
                .tables
                .values()
                .any(|table| table.columns.is_none()),
            missing_rls: observed
                .tables
                .values()
                .any(|table| table.row_security.is_none()),
            relations: observed
                .tables
                .keys()
                .chain(observed.views.keys())
                .cloned()
                .collect(),
        }
    }
}

pub(super) fn database(
    state: &SchemaState,
    database_projection: &Snapshot,
    observed: &ObservedCoverage,
    scope: Option<&str>,
) -> BTreeSet<Category> {
    let mut complete = BTreeSet::from(Category::ALL);
    if observed.missing_columns {
        complete.remove(&Category::Columns);
    }
    if observed.missing_rls {
        complete.remove(&Category::Rls);
    }
    for ((schema, name), relation) in &state.relations {
        if database_projection
            .schema
            .as_deref()
            .is_some_and(|selected| schema != selected)
            || !database_projection
                .tables
                .contains_key(&format_relation_key(
                    schema,
                    name,
                    database_projection.schema.as_deref(),
                ))
        {
            continue;
        }
        if scope.is_some_and(|scope| schema != scope) {
            complete.retain(|category| replay(relation, *category));
        } else {
            let observed_key = format_relation_key(schema, name, scope);
            if !observed.relations.contains(&observed_key) {
                complete
                    .retain(|category| *category == Category::Rls || replay(relation, *category));
            }
        }
    }
    for statement in &state.opaque_statements {
        let covered = match &statement.target {
            Some((target_schema, target_name)) => {
                let observed_key = format_relation_key(target_schema, target_name, scope);
                let projected_key = format_relation_key(
                    target_schema,
                    target_name,
                    database_projection.schema.as_deref(),
                );
                !scope.is_some_and(|scope| target_schema != scope)
                    && (observed.relations.contains(&observed_key)
                        || !database_projection.tables.contains_key(&projected_key))
            }
            None => !(database_projection.schema.is_none() && scope.is_some()),
        };
        if opaque_in_scope(statement, database_projection.schema.as_deref()) && !covered {
            for category in &statement.categories {
                complete.remove(category);
            }
        }
    }
    complete
}

pub(super) fn observed_untargeted(
    observed: &Snapshot,
    replay_schema: Option<&str>,
) -> BTreeSet<Category> {
    if replay_schema.is_none() && observed.schema.is_some() {
        return BTreeSet::new();
    }
    let mut categories = BTreeSet::from(Category::ALL);
    for table in observed.tables.values() {
        if table.columns.is_none() {
            categories.remove(&Category::Columns);
        }
        if table.row_security.is_none() {
            categories.remove(&Category::Rls);
        }
    }
    categories
}

pub(super) fn output_key(
    key: &str,
    observed_schema: Option<&str>,
    replay_schema: Option<&str>,
) -> String {
    if replay_schema.is_none() {
        if let Some(schema) = observed_schema {
            let (qualified, name) = split_name(key);
            return format_relation_key(qualified.as_deref().unwrap_or(schema), &name, None);
        }
    }
    key.to_owned()
}

pub(super) fn static_snapshot(state: &SchemaState, schema: Option<&str>) -> Snapshot {
    let mut snapshot = snapshot_from_state(state, schema);
    for ((owner, name), relation) in &state.relations {
        if schema.is_some_and(|schema| owner != schema) {
            continue;
        }
        let key = format_relation_key(owner, name, schema);
        if let Some(table) = snapshot.tables.get_mut(&key) {
            if relation.row_security_provenance.is_none() {
                table.row_security = None;
            }
            for (name, source) in &relation.indexes {
                let name = no_mistakes_postgres_sql::idents::pg_quote_ident(name);
                let Some(index) = table.indexes.get_mut(&name) else {
                    continue;
                };
                index.migration_ordering = relation.coverage.indexes.is_proven()
                    && relation.coverage.columns.is_proven()
                    && migration_ordering(source);
                index.static_uniqueness = index.constraint_backed;
                withhold_index_state(index);
            }
        }
    }
    for view in snapshot.views.values_mut() {
        if let Some(indexes) = view.indexes.as_mut() {
            for index in indexes.values_mut() {
                withhold_index_state(index);
            }
        }
    }
    snapshot
}

fn migration_ordering(index: &no_mistakes_postgres_sql::SchemaIndex) -> bool {
    index.proven
        && index.predicate.is_none()
        && index.access_method.eq_ignore_ascii_case("btree")
        && index.ast.as_ref().is_none_or(|ast| !ast.concurrently)
        && index.keys.first().is_some_and(|key| key.ordering_supported)
}

pub(super) fn withhold_index_state(index: &mut SnapshotIndex) {
    index.state_unobserved = true;
    index.valid = false;
    index.ready = false;
    index.live = Some(false);
}

pub(super) fn parent_omitted_leaves(source: &Snapshot) -> BTreeMap<String, u32> {
    source
        .tables
        .iter()
        .filter_map(|(key, table)| {
            table
                .omitted_partition_leaves
                .map(|count| (key.clone(), count))
        })
        .collect()
}

#[cfg(test)]
mod tests;
