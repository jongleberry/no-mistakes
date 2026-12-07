use super::super::{merge, CatalogTreatment};
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaCoverageCategory, SchemaState};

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

#[test]
fn untargeted_opaque_statement_preserves_complete_scoped_catalog() {
    let facts = extract_migration_facts(
        "CREATE TABLE public.items (id integer); DROP TYPE legacy CASCADE;",
    );
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    assert!(state.opaque_statements.iter().any(|s| s.target.is_none()));
    let catalog_facts = extract_migration_facts("CREATE TABLE public.items (id integer);");
    let catalog_state = SchemaState::from_named_files(&[("01.sql", &catalog_facts)]);
    let snapshot = crate::catalog::from_state::snapshot_from_state(&catalog_state, Some("public"));

    let result = merge::merge(
        &state,
        Some("public"),
        "catalog.json".into(),
        snapshot,
        Default::default(),
    )
    .unwrap();
    for category in SchemaCoverageCategory::ALL {
        assert!(result.has_complete_category(category), "{category:?}");
        assert!(
            result.has_complete_database_category(category),
            "{category:?}"
        );
    }
    assert_eq!(
        result.project(CatalogTreatment::Sql).unwrap().coverage(),
        crate::CatalogCoverage::Complete
    );
    assert_eq!(
        result
            .project(CatalogTreatment::Database)
            .unwrap()
            .coverage(),
        crate::CatalogCoverage::Complete
    );

    let multi_facts = extract_migration_facts(
        "CREATE TABLE public.items (id integer); CREATE TABLE audit.events (id integer); DROP TYPE legacy CASCADE;",
    );
    let multi_state = SchemaState::from_named_files(&[("01.sql", &multi_facts)]);
    let single_snapshot =
        crate::catalog::from_state::snapshot_from_state(&catalog_state, Some("public"));
    let multi = merge::merge(
        &multi_state,
        None,
        "catalog.json".into(),
        single_snapshot,
        Default::default(),
    )
    .unwrap();
    assert!(!multi.has_complete_category(SchemaCoverageCategory::Columns));
    assert!(!multi.has_complete_database_category(SchemaCoverageCategory::Columns));
}

#[test]
fn matching_check_string_and_varchar_casts_reconcile_while_no_inherit_and_type_drift_conflict() {
    let root = super::fixture_root();
    let name = "check-casts-migration.sql";
    let sql = include_str!(
        "../../../../../../fixtures/postgres/schema-supplement/check-casts-migration.sql"
    );
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let result = super::supplement_from_file(
        &state,
        Some("public"),
        &root,
        "check-casts-catalog.json",
        &crate::test_support::FsSources,
    )
    .unwrap();
    let objects: Vec<_> = result
        .conflicts
        .iter()
        .map(|conflict| conflict.object.as_str())
        .collect();
    assert_eq!(
        objects,
        [
            "column:public.entries.label",
            "constraint:public.entries.array_cast_drift",
            "constraint:public.entries.custom_fn_drift",
            "constraint:public.entries.grouping_drift",
            "constraint:public.entries.no_inherit_drift",
            "constraint:public.entries.null_group_drift",
            "constraint:public.entries.type_changed_non_empty",
        ]
    );
}
