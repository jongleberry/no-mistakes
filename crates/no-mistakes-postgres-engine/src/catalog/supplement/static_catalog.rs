use super::{build, skip, static_snapshot, Result, SchemaCatalog, SchemaState};

mod omissions;

pub fn static_projection(state: &SchemaState, schema: Option<&str>) -> Result<SchemaCatalog> {
    build_static(
        state,
        schema,
        static_snapshot(state, schema),
        Default::default(),
    )
}

pub fn static_query_projection(
    state: &SchemaState,
    schema: Option<&str>,
    omitted: std::collections::BTreeSet<(String, String)>,
) -> Result<SchemaCatalog> {
    let mut snapshot = static_snapshot(state, schema);
    let mut omitted_views = std::collections::BTreeSet::new();
    let mut unresolved = std::collections::BTreeSet::new();
    let mut tables = std::collections::BTreeSet::new();
    let mut local_tables = std::collections::BTreeSet::new();
    let index_removals = omissions::local_index_removals(state, &omitted);
    use crate::catalog::from_state::format_relation_key;
    use crate::catalog::names::normalize_table_name;
    use no_mistakes_postgres_sql::SchemaRelationKind;
    for key in omitted {
        let name = format_relation_key(&key.0, &key.1, schema);
        match state.omitted_relation_kind(&key) {
            Some(SchemaRelationKind::View | SchemaRelationKind::MaterializedView) => {
                snapshot.views.remove(&name);
                omitted_views.insert(normalize_table_name(&name));
            }
            Some(
                SchemaRelationKind::Table
                | SchemaRelationKind::PartitionedTable
                | SchemaRelationKind::ForeignTable,
            ) => {
                if index_removals.contains(&key) {
                    if let Some(table) = snapshot.tables.get_mut(&name) {
                        use crate::catalog::from_state::convert_index;
                        use no_mistakes_postgres_sql::idents::pg_quote_ident;
                        table.indexes.extend(
                            state.relations[&key]
                                .indexes
                                .values()
                                .filter(|index| index.proven && index.constraint_backed)
                                .map(|index| (pg_quote_ident(&index.name), convert_index(index))),
                        );
                    }
                    local_tables.insert(name);
                } else {
                    tables.insert(name);
                }
            }
            None => {
                unresolved.insert(normalize_table_name(&name));
                tables.insert(name);
            }
        }
    }
    let mut skipped = skip::SkippedObjects::from_tables(tables)
        .apply_with_local_table_omissions(&mut snapshot, &local_tables);
    skipped.tables.retain(|key| !unresolved.contains(key));
    skipped.views = omitted_views;
    skipped.unresolved_relations = unresolved;
    let mut catalog = build_static(state, schema, snapshot, skipped)?;
    catalog.locations.scoped_query_omissions = omissions::collect(state, &catalog, schema);
    if schema.is_none() {
        preserve_bare_name_ambiguity(&catalog);
    }
    Ok(catalog)
}

// A qualified relation omitted for uncertain coverage can still be the target of a bare name.
fn preserve_bare_name_ambiguity(catalog: &SchemaCatalog) {
    use crate::catalog::{fallback, names};
    let mut tables = fallback::build(&catalog.model_tables);
    let mut views = fallback::build(&catalog.views);
    for key in catalog.skipped.relation_names() {
        if catalog.skipped.proof_only_tables.contains(key) {
            continue;
        }
        let (_, bare) = names::split_key(key);
        tables.unique.insert(bare.clone(), None);
        views.unique.insert(bare, None);
    }
    let _ = catalog.relation_fallback.set(tables);
    let _ = catalog.view_fallback.set(views);
}

fn build_static(
    state: &SchemaState,
    schema: Option<&str>,
    snapshot: crate::catalog::snapshot::Snapshot,
    skipped: crate::catalog::skipped::SkippedCatalogObjects,
) -> Result<SchemaCatalog> {
    let mut locations = crate::catalog::locations::CatalogLocations::default();
    locations.record_migration_indexes(&snapshot);
    let mut catalog = build::from_snapshot("<static-schema>", snapshot)?;
    catalog.locations = locations;
    catalog.set_skipped_objects(skipped);
    for (owner, name) in state.possible_inheritance_parents() {
        if schema.is_some_and(|selected| owner != selected) {
            continue;
        }
        let key = crate::catalog::from_state::format_relation_key(owner, name, schema);
        let key = crate::catalog::names::normalize_table_name(&key);
        if catalog.model_tables.contains_key(&key) {
            catalog.inheritance_parents.insert(key.clone());
            if catalog.descendant_presence.get(&key) == Some(&false) {
                catalog.descendant_presence.remove(&key);
            }
        }
    }
    catalog
        .locations
        .record_schema_locations(state, schema, true);
    Ok(catalog)
}
