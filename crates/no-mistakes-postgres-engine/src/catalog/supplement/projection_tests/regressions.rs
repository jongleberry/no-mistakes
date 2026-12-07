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

#[test]
fn check_normalization_handles_casts_builtins_negations_and_unparseable_checks() {
    let sql = "
        CREATE TABLE items (
            name text,
            code varchar(16),
            status varchar(16),
            other text,
            CONSTRAINT rev_literal CHECK ('' <> name),
            CONSTRAINT negated CHECK (NOT (name <> '')),
            CONSTRAINT is_null_chk CHECK ((name <> '') IS NULL),
            CONSTRAINT is_not_null_chk CHECK ((name <> '') IS NOT NULL),
            CONSTRAINT trimmed CHECK (btrim(code) <> ''),
            CONSTRAINT coalesced CHECK (coalesce(code, '') <> ''),
            CONSTRAINT len_chk CHECK (length(code) > 0),
            CONSTRAINT qual_lower CHECK (pg_catalog.lower(code) <> ''),
            CONSTRAINT concat_chk CHECK (name || 'x' <> ''),
            CONSTRAINT text_not_in CHECK (name NOT IN ('a', 'b')),
            CONSTRAINT varchar_not_in CHECK (status NOT IN ('open', 'closed')),
            CONSTRAINT varchar_in CHECK (code IN ('a', 'b')),
            CONSTRAINT text_in CHECK (name IN ('a', 'b')),
            CONSTRAINT custom_unary CHECK (validate_bool((NOT (name <> '')))),
            CONSTRAINT custom_notnull CHECK (validate_bool((name <> '') IS NOT NULL)),
            CONSTRAINT custom_nested CHECK (outer_fn(validate_code((code)))),
            CONSTRAINT custom_cast CHECK (app.lower(code)),
            CONSTRAINT app_lower_drift CHECK (app.lower(code)),
            CONSTRAINT any_non_array CHECK (name = ''),
            CONSTRAINT missing_arr_cast CHECK (code IN ('a')),
            CONSTRAINT wrong_arr_cast CHECK (code IN ('a')),
            CONSTRAINT unparseable CHECK (name <> '')
        );
    ";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let result = super::super::supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "coverage": "complete",
            "formatVersion": 2,
            "schema": "public",
            "tables": {
                "items": {
                    "columns": {
                        "name": {"dataType": "text", "nullable": true, "ordinalPosition": 1},
                        "code": {"dataType": "character varying(16)", "nullable": true, "ordinalPosition": 2},
                        "status": {"dataType": "character varying(16)", "nullable": true, "ordinalPosition": 3},
                        "other": {"dataType": "text", "nullable": true, "ordinalPosition": 4}
                    },
                    "checkConstraints": {
                        "rev_literal": {"definition": "CHECK ((''::text <> name))", "validated": true},
                        "negated": {"definition": "CHECK ((NOT (name <> ''::text)))", "validated": true},
                        "is_null_chk": {"definition": "CHECK (((name <> ''::text) IS NULL))", "validated": true},
                        "is_not_null_chk": {"definition": "CHECK (((name <> ''::text) IS NOT NULL))", "validated": true},
                        "trimmed": {"definition": "CHECK ((btrim((code)::text) <> ''::text))", "validated": true},
                        "coalesced": {"definition": "CHECK ((COALESCE((code)::text, ''::text) <> ''::text))", "validated": true},
                        "len_chk": {"definition": "CHECK ((length((code)::text) > 0))", "validated": true},
                        "qual_lower": {"definition": "CHECK ((pg_catalog.lower((code)::text) <> ''::text))", "validated": true},
                        "concat_chk": {"definition": "CHECK (((name || 'x'::text) <> ''::text))", "validated": true},
                        "text_not_in": {"definition": "CHECK ((name <> ALL (ARRAY['a'::text, 'b'::text])))", "validated": true},
                        "varchar_not_in": {"definition": "CHECK (((status)::text <> ALL ((ARRAY['open'::character varying, 'closed'::character varying])::text[])))", "validated": true},
                        "varchar_in": {"definition": "CHECK (((code)::text IN ('a'::character varying, 'b'::character varying)))", "validated": true},
                        "text_in": {"definition": "CHECK ((name IN ('a'::text, 'b'::text)))", "validated": true},
                        "custom_unary": {"definition": "CHECK (validate_bool(NOT (name <> '')))", "validated": true},
                        "custom_notnull": {"definition": "CHECK (validate_bool((name <> '') IS NOT NULL))", "validated": true},
                        "custom_nested": {"definition": "CHECK (outer_fn(validate_code(code)))", "validated": true},
                        "custom_cast": {"definition": "CHECK (app.lower((code)::varchar))", "validated": true},
                        "app_lower_drift": {"definition": "CHECK (app.lower((code)::text))", "validated": true},
                        "any_non_array": {"definition": "CHECK ((name = ANY (other)))", "validated": true},
                        "missing_arr_cast": {"definition": "CHECK (((code)::text = ANY (ARRAY['a'::character varying])))", "validated": true},
                        "wrong_arr_cast": {"definition": "CHECK (((code)::text = ANY ((ARRAY['a'::character varying])::integer[])))", "validated": true},
                        "unparseable": {"definition": "CHECK (((", "validated": true}
                    }
                }
            }
        }),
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
            "constraint:public.items.any_non_array",
            "constraint:public.items.app_lower_drift",
            "constraint:public.items.custom_cast",
            "constraint:public.items.missing_arr_cast",
            "constraint:public.items.unparseable",
            "constraint:public.items.wrong_arr_cast",
        ]
    );
}

#[test]
fn skip_treatment_tracks_composite_pk_fk_qualified_checks_and_partitions() {
    let sql = "
        CREATE TABLE parents (id integer PRIMARY KEY);
        CREATE TABLE items (
            id bigint,
            tenant_id integer,
            code text,
            other integer,
            PRIMARY KEY (id, tenant_id),
            UNIQUE (id, code),
            FOREIGN KEY (id, tenant_id) REFERENCES parents (id, id),
            CONSTRAINT items_qualified_chk CHECK (items.id > 0 AND items.other > 0)
        );
        CREATE TABLE part_col (
            id bigint,
            created_at date
        ) PARTITION BY RANGE (id);
        CREATE TABLE part_expr (
            id bigint,
            created_at date
        ) PARTITION BY RANGE (date_trunc('day', created_at));
    ";
    let db_sql = sql.replacen("id bigint", "id integer", 3);
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let db_facts = extract_migration_facts(&db_sql);
    let db_state = SchemaState::from_named_files(&[("01.sql", &db_facts)]);
    let mut snapshot = crate::catalog::from_state::snapshot_from_state(&db_state, Some("public"));
    snapshot
        .tables
        .get_mut("part_expr")
        .unwrap()
        .physical_partition = Some(crate::catalog::snapshot::SnapshotPartition {
        key: "RANGE (date_trunc('day', created_at))".into(),
        default_only: None,
    });
    let result = super::merge::merge(
        &state,
        Some("public"),
        "catalog.json".into(),
        snapshot,
        Default::default(),
    )
    .unwrap();
    let sql_cat = result.project(CatalogTreatment::Sql).unwrap();
    assert!(sql_cat.skipped().is_empty());

    let skipped = result.project(CatalogTreatment::Skip).unwrap();
    let s = skipped.skipped();
    assert!(!s.is_empty());
    assert!(s.has_column("items", "id"));
    assert!(s.dropped_primary_key("items"));
    assert!(s.dropped_primary_key_column("items", "tenant_id"));
    assert!(s.dropped_foreign_key("items", "tenant_id"));
    assert!(s.dropped_check_for_column("items", "other"));
    assert!(s.dropped_partition("part_col"));
    assert!(!s.dropped_partition("part_expr"));
    assert!(skipped.table("part_expr").unwrap().partition_key.is_some());

    let expr_sql = "
        CREATE TABLE part_expr_hit (id bigint, created_at date) PARTITION BY RANGE (date_trunc('day', id));
    ";
    let expr_facts = extract_migration_facts(expr_sql);
    let expr_state = SchemaState::from_named_files(&[("01.sql", &expr_facts)]);
    let expr_res = super::super::supplement_from_value(
        &expr_state,
        Some("public"),
        serde_json::json!({
            "coverage": "complete",
            "formatVersion": 2,
            "schema": "public",
            "tables": {
                "part_expr_hit": {
                    "relationKind": "partitioned table",
                    "columns": {
                        "id": {"dataType": "integer", "nullable": true, "ordinalPosition": 1},
                        "created_at": {"dataType": "date", "nullable": true, "ordinalPosition": 2}
                    },
                    "physicalPartition": {"key": "RANGE (date_trunc('day', id))"}
                }
            }
        }),
    )
    .unwrap();
    let expr_skip = expr_res.project(CatalogTreatment::Skip).unwrap();
    assert!(expr_skip.skipped().dropped_partition("part_expr_hit"));

    let mut snap = crate::catalog::from_state::snapshot_from_state(&expr_state, Some("public"));
    let table = snap.tables.get_mut("part_expr_hit").unwrap();
    table.check_constraints.insert(
        "bad".into(),
        crate::catalog::snapshot::SnapshotCheck {
            definition: "CHECK (((".into(),
            validated: true,
        },
    );
    table.physical_partition = Some(crate::catalog::snapshot::SnapshotPartition {
        key: "INVALID (((".into(),
        default_only: None,
    });
    let mut skipped_objects = super::super::skip::SkippedObjects::default();
    skipped_objects.record(
        "part_expr_hit",
        &[super::super::CatalogConflict {
            object: "column:public.part_expr_hit.id".into(),
            relation: "public.part_expr_hit".into(),
            category: Some(SchemaCoverageCategory::Columns),
            migration: crate::SchemaProvenance::new("01.sql", 1),
            field: "dataType",
            migration_value: serde_json::json!("bigint"),
            catalog_value: serde_json::json!("integer"),
        }],
    );
    let applied = skipped_objects.apply(&mut snap);
    assert!(applied.dropped_check_for_column("part_expr_hit", "any"));
    assert!(applied.dropped_partition("part_expr_hit"));
}
