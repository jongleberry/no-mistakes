use super::{
    merge, supplement_from_file, tests::fixture_root, CatalogSupplement, CatalogTreatment,
};
use crate::{test_support::FsSources, SchemaState};
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaCoverageCategory};

#[test]
fn skip_column_drift_retains_independent_columns_and_keys() {
    let root = fixture_root();
    let load = |name: &str| {
        let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
        SchemaState::from_named_files(&[(name, &facts)])
    };
    let migration = load("column-skip-migration.sql");
    let snapshot = crate::catalog::from_state::snapshot_from_state(
        &load("column-skip-database.sql"),
        Some("public"),
    );
    let result: CatalogSupplement = merge::merge(
        &migration,
        Some("public"),
        "column-skip-database.sql".to_string(),
        snapshot,
        Default::default(),
    )
    .unwrap();
    assert_eq!(result.conflicts.len(), 1);
    let skip = result.project(CatalogTreatment::Skip).unwrap();
    assert_eq!(skip.coverage(), crate::CatalogCoverage::Partial);
    let table = skip.table("entries").unwrap();
    assert_eq!(table.columns.len(), 1);
    assert_eq!(table.columns[0].name, "email");
    assert!(table.primary_key.is_none());
    assert_eq!(table.indexes.len(), 1);
    assert_eq!(table.indexes[0].name, "entries_email_key");
    let links = skip.table("entry_links").unwrap();
    assert_eq!(links.primary_key.as_deref(), Some(["id".into()].as_slice()));
    assert_eq!(links.foreign_keys.len(), 1);
    assert_eq!(links.foreign_keys[0].name, "entry_links_entry_email_fkey");
}

#[test]
fn omitted_columns_are_unknown_but_explicit_empty_inventory_is_evidence() {
    let root = fixture_root();
    let name = "column-inventory.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let load =
        |name| supplement_from_file(&state, Some("public"), &root, name, &FsSources).unwrap();
    let omitted = load("column-inventory-omitted.json");
    assert!(!omitted.has_complete_category(SchemaCoverageCategory::Columns));
    assert!(!omitted
        .conflicts
        .iter()
        .any(|conflict| conflict.category == Some(SchemaCoverageCategory::Columns)));
    let catalog = omitted.project(CatalogTreatment::Sql).unwrap();
    assert_eq!(catalog.table("entries").unwrap().columns[0].name, "id");
    let copied_statement = state
        .opaque_statements
        .iter()
        .find(|statement| {
            statement
                .target
                .as_ref()
                .is_some_and(|(_, name)| name == "copied")
                && statement
                    .categories
                    .contains(&SchemaCoverageCategory::Columns)
        })
        .expect("fixture must contain an opaque copied-column statement");
    assert!(!omitted.resolves_statement(copied_statement));

    let empty = load("column-inventory-empty.json");
    assert!(empty
        .conflicts
        .iter()
        .any(|conflict| conflict.object == "column:public.entries.id"
            && conflict.field == "presence"));
    assert!(empty.resolves_statement(copied_statement));
}

#[test]
fn observation_qualifies_nonpublic_relations_in_a_multischema_projection() {
    let root = fixture_root();
    let name = "review-scope.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let result = super::supplement_from_value(
        &state,
        None,
        serde_json::from_reader(std::fs::File::open(root.join("review-audit-scope.json")).unwrap())
            .unwrap(),
    )
    .unwrap();
    let catalog = result.project(CatalogTreatment::Sql).unwrap();
    assert!(catalog.relation("public.entries").is_some());
    let inherited = catalog.table("audit.inherited_entries").unwrap();
    assert_eq!(inherited.inherited_from, ["audit.entries"]);
    let child = catalog.table("audit.events_today").unwrap();
    assert_eq!(child.partition_of.as_deref(), Some("audit.events"));
    assert_eq!(child.foreign_keys[0].referenced_table, "audit.events");
    assert_eq!(catalog.views().next().unwrap().name, "audit.daily_events");
    assert_eq!(catalog.functions().count(), 1);
    assert!(!result.has_complete_category(SchemaCoverageCategory::Columns));
}

#[test]
fn dropped_tables_only_survive_in_the_database_projection() {
    let root = fixture_root();
    let migration = "dropped-tables.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(migration)).unwrap());
    let state = SchemaState::from_named_files(&[(migration, &facts)]);
    let result = supplement_from_file(
        &state,
        Some("public"),
        &root,
        "dropped-tables.json",
        &FsSources,
    )
    .unwrap();

    assert_eq!(result.conflicts.len(), 2);
    for (table, line) in [("legacy_accounts", 8), ("retired", 2)] {
        let conflict = result
            .conflicts
            .iter()
            .find(|conflict| conflict.object == format!("table:public.{table}"))
            .unwrap();
        assert_eq!(conflict.field, "presence");
        assert_eq!(conflict.migration.file, migration);
        assert_eq!(conflict.migration.line, line);
    }
    for policy in [CatalogTreatment::Sql, CatalogTreatment::Skip] {
        let projected = result.project(policy).unwrap();
        assert!(projected.table("retired").is_none());
        assert!(projected.table("legacy_accounts").is_none());
        assert!(projected.table("ephemeral").is_some());
        assert_eq!(
            projected.table("rebuilt").unwrap().columns[0].name,
            "new_id"
        );
    }
    let database = result.project(CatalogTreatment::Database).unwrap();
    assert!(database.table("retired").is_some());
    assert!(database.table("legacy_accounts").is_some());
}

#[test]
fn missing_catalog_table_preserves_proven_replay_categories() {
    let root = fixture_root();
    let migration = "column-skip-migration.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(migration)).unwrap());
    let state = SchemaState::from_named_files(&[(migration, &facts)]);
    let result = supplement_from_file(
        &state,
        Some("public"),
        &root,
        "dropped-tables.json",
        &FsSources,
    )
    .unwrap();

    for category in [
        SchemaCoverageCategory::Columns,
        SchemaCoverageCategory::Constraints,
        SchemaCoverageCategory::Indexes,
        SchemaCoverageCategory::Partitions,
    ] {
        assert!(result.has_complete_category(category), "{category:?}");
    }
    assert!(!result.has_complete_category(SchemaCoverageCategory::Rls));
    assert!(!result.has_complete_database_index_state());
    assert!(result.has_complete_database_projection_index_state());
    assert!(result.conflicts.iter().any(|conflict| {
        conflict.object == "table:public.entries"
            && conflict.field == "relationKind"
            && conflict.catalog_value.is_null()
    }));
    assert!(result
        .project(CatalogTreatment::Sql)
        .unwrap()
        .table("entries")
        .is_some());
    assert!(result
        .project(CatalogTreatment::Database)
        .unwrap()
        .table("entries")
        .is_none());
}

#[test]
fn omitted_index_liveness_keeps_withheld_static_state() {
    let sql = "CREATE TABLE public.items (id integer, email text); CREATE UNIQUE INDEX items_email_idx ON public.items (email);";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let mut snapshot = crate::catalog::from_state::snapshot_from_state(&state, Some("public"));
    let supplied = snapshot
        .tables
        .get_mut("items")
        .unwrap()
        .indexes
        .get_mut("items_email_idx")
        .unwrap();
    supplied.valid = true;
    supplied.ready = true;
    supplied.live = None;

    let result = merge::merge(
        &state,
        Some("public"),
        "catalog.json".into(),
        snapshot,
        Default::default(),
    )
    .unwrap();
    assert_eq!(
        result.sql.tables["items"].indexes["items_email_idx"].live,
        Some(false)
    );
    let catalog = result.project(CatalogTreatment::Sql).unwrap();
    let index = &catalog.table("items").unwrap().indexes[0];
    assert!(index.valid && index.ready && !index.live);
}

#[test]
fn out_of_scope_opaque_index_keeps_public_index_coverage() {
    let facts = extract_migration_facts(
        "CREATE TABLE public.items (id integer PRIMARY KEY); CREATE TABLE audit.events (id integer); CREATE INDEX ON audit.events (id);",
    );
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let public_facts =
        extract_migration_facts("CREATE TABLE public.items (id integer PRIMARY KEY);");
    let public_state = SchemaState::from_named_files(&[("01.sql", &public_facts)]);
    let snapshot = crate::catalog::from_state::snapshot_from_state(&public_state, Some("public"));

    let result = merge::merge(
        &state,
        Some("public"),
        "catalog.json".into(),
        snapshot,
        Default::default(),
    )
    .unwrap();
    assert!(result.has_complete_category(SchemaCoverageCategory::Indexes));
    assert_eq!(
        result
            .project(CatalogTreatment::Database)
            .unwrap()
            .coverage(),
        crate::CatalogCoverage::Complete
    );
}

#[test]
fn unknown_partition_fallback_preserves_migration_relation_kind() {
    let facts = extract_migration_facts(
        "CREATE TABLE public.logs (id integer, created_at date) PARTITION BY RANGE (created_at); ALTER TABLE public.logs ATTACH PARTITION public.missing_leaf FOR VALUES FROM ('2025-01-01') TO ('2025-02-01');",
    );
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let stale_facts =
        extract_migration_facts("CREATE TABLE public.logs (id integer, created_at date);");
    let stale_state = SchemaState::from_named_files(&[("01.sql", &stale_facts)]);
    let snapshot = crate::catalog::from_state::snapshot_from_state(&stale_state, Some("public"));

    let result = merge::merge(
        &state,
        Some("public"),
        "catalog.json".into(),
        snapshot,
        Default::default(),
    )
    .unwrap();
    assert!(
        result
            .conflicts
            .iter()
            .any(|conflict| conflict.object == "table:public.logs"
                && conflict.field == "relationKind")
    );
    assert_eq!(result.sql.tables["logs"].relation_kind, "partitioned table");
}
