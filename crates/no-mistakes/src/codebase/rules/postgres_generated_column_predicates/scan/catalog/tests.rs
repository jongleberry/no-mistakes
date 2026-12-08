use super::super::super::tests::fixture;
fn live_cols(s: &[&crate::codebase::postgres::SqlSchemaFileFacts]) -> super::LiveColumns { super::live_columns_and_temp_prefixes(s).0 }

#[test]
fn guarded_creates_use_the_creation_namespace_with_temporary_shadows() {
    let text = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-generated-column-predicates/fixture/creation-namespace/sql/schema.sql"
    ));
    let file = crate::codebase::postgres::extract_migration_facts(text);
    let live = live_cols(&[&file]);
    assert_eq!(live.len(), 5);
    for table in ["items", "public.qualified_items"] {
        assert!(live[table]["id"].is_primary_key);
        assert!(live[table]["derived"].is_generated);
        assert!(!live[table].contains_key("replacement"));
    }
    assert_eq!(live["audit.scoped_items"].len(), 1);
    assert!(live["public.scoped_items"]["derived"].is_generated);
    assert!(!live["public.scoped_items"].contains_key("replacement"));
    let index = super::column_index(&live);
    assert_eq!(index.resolve("scoped_items"), "scoped_items");
    assert_eq!(index.resolve("singleton"), "public.singleton");
}

#[test]
fn manually_constructed_schema_facts_keep_legacy_table_compatibility() {
    let root = fixture("review-followups");
    let text = std::fs::read_to_string(root.join("sql/schema.sql")).unwrap();
    let mut file = crate::codebase::postgres::extract_migration_facts(&text);
    file.table_events.clear();
    file.table_events_collected = false;
    let live = live_cols(&[&file]);
    assert!(live.contains_key("orders"));
}

#[test]
fn replay_handles_legacy_quoted_names_and_unresolved_ddl_owners() {
    let text = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-generated-column-predicates/unit-fixture/replay-ownership.sql"
    ));
    let mut facts = crate::codebase::postgres::extract_migration_facts(text);
    let live = live_cols(&[&facts]);
    assert!(live["items"]["g"].is_generated);
    assert!(!live.contains_key("public.items"));
    for table in ["first_schema.shared", "second_schema.shared"] {
        assert!(!live[table].contains_key("g"));
    }
    facts.table_events.clear();
    facts.table_events_collected = false;
    let legacy = live_cols(&[&facts]);
    assert!(legacy["legacy spaced name"]["g"].is_generated);
}

#[test]
fn conditional_alter_does_not_add_columns_to_absent_tables() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/conditional-alter",
    );
    let text = std::fs::read_to_string(root.join("schema.sql")).unwrap();
    let file = crate::codebase::postgres::extract_migration_facts(&text);
    let live = live_cols(&[&file]);
    assert!(!live.contains_key("absent"));
    assert!(live["orders"]["computed"].is_generated);
    assert!(!live["orders"]["updated_at"].is_generated);
}

#[test]
fn drop_column_removes_dropped_generated_columns_from_live_catalog() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-explicit-columns/fixture/catalog-generated-identity",
    );
    let text = std::fs::read_to_string(root.join("migration.sql")).unwrap();
    let file = crate::codebase::postgres::extract_migration_facts(&text);
    let live = live_cols(&[&file]);
    assert!(!live["dropped_items"].contains_key("derived"));
    assert!(live["dropped_items"].contains_key("value"));
}

#[test]
fn dropping_composite_primary_key_member_clears_surviving_primary_key_flags() {
    let sql = "\
CREATE TABLE composite (
    a text,
    b text,
    extra text,
    g text GENERATED ALWAYS AS (lower(b)) STORED,
    PRIMARY KEY (a, b)
);
ALTER TABLE composite DROP COLUMN extra;
CREATE TABLE broken_pk (
    a text,
    b text,
    g text GENERATED ALWAYS AS (lower(b)) STORED,
    PRIMARY KEY (a, b)
);
ALTER TABLE broken_pk DROP COLUMN a;
CREATE TABLE cascaded (
    a text PRIMARY KEY,
    g text GENERATED ALWAYS AS (lower(a)) STORED
);
ALTER TABLE cascaded DROP COLUMN a CASCADE;";
    let file = crate::codebase::postgres::extract_migration_facts(sql);
    let live = live_cols(&[&file]);
    assert!(live["composite"]["a"].is_primary_key);
    assert!(live["composite"]["b"].is_primary_key);
    assert!(!live["broken_pk"]["b"].is_primary_key);
    assert!(!live["cascaded"].contains_key("g"));
    let opts = super::super::super::compile::compile_options(&super::super::super::Options {
        functions: Some(vec!["lower".to_string()]),
        require_argument_is_primary_key: Some(true),
        ..Default::default()
    })
    .unwrap();
    assert!(super::tracked_columns(&live, &opts).is_empty());
}

#[test]
fn drop_column_resolves_qualified_and_unqualified_tables_while_guarding_ambiguity() {
    let sql = "\
CREATE TABLE public.items (id text PRIMARY KEY, derived text GENERATED ALWAYS AS (lower(id)) STORED);
ALTER TABLE items DROP COLUMN derived;
CREATE TABLE plain_items (id text PRIMARY KEY, derived text GENERATED ALWAYS AS (lower(id)) STORED);
ALTER TABLE public.plain_items DROP COLUMN derived;
CREATE TABLE public.shared (id text PRIMARY KEY, derived text GENERATED ALWAYS AS (lower(id)) STORED);
CREATE TABLE audit.shared (id text PRIMARY KEY, derived text);
ALTER TABLE shared DROP COLUMN derived;
CREATE TABLE temp_shadowed (id text PRIMARY KEY, derived text GENERATED ALWAYS AS (lower(id)) STORED);
CREATE TEMP TABLE temp_shadowed (id text PRIMARY KEY, derived text);
ALTER TABLE temp_shadowed DROP COLUMN derived;
CREATE TABLE recreated (id text PRIMARY KEY, derived text);
ALTER TABLE recreated
  ADD COLUMN derived text GENERATED ALWAYS AS (lower(id)) STORED,
  DROP COLUMN derived;";
    let file = crate::codebase::postgres::extract_migration_facts(sql);
    let live = live_cols(&[&file]);
    assert!(!live["public.items"].contains_key("derived"));
    assert!(!live["public.plain_items"].contains_key("derived"));
    assert!(live["public.shared"].contains_key("derived"));
    assert!(live["temp_shadowed"].contains_key("derived"));
    assert!(live["recreated"]["derived"].is_generated);
    let opts = super::super::super::compile::compile_options(&super::super::super::Options {
        functions: Some(vec!["lower".to_string()]),
        require_argument_is_primary_key: Some(true),
        ..Default::default()
    })
    .unwrap();
    let tracked: Vec<_> = super::tracked_columns(&live, &opts)
        .into_iter()
        .map(|item| (item.table, item.column))
        .collect();
    assert_eq!(
        tracked,
        vec![
            ("public.shared".to_string(), "derived".to_string()),
            ("recreated".to_string(), "derived".to_string()),
            ("temp_shadowed".to_string(), "derived".to_string()),
        ]
    );
}

#[test]
fn cascade_drop_clears_primary_key_when_cascaded_column_is_in_pk() {
    let sql = "\
CREATE TABLE broken (
    a text,
    b text,
    g text GENERATED ALWAYS AS (lower(a)) STORED,
    h text GENERATED ALWAYS AS (lower(b)) STORED,
    PRIMARY KEY (g, b)
);
ALTER TABLE broken DROP COLUMN a CASCADE;
CREATE TABLE chained (
    a text,
    b text,
    g text GENERATED ALWAYS AS (lower(a)) STORED,
    k text GENERATED ALWAYS AS (lower(g)) STORED,
    h text GENERATED ALWAYS AS (lower(b)) STORED,
    PRIMARY KEY (k, b)
);
ALTER TABLE chained DROP COLUMN a CASCADE;
CREATE TABLE preserved (
    a text,
    b text PRIMARY KEY,
    g text GENERATED ALWAYS AS (lower(a)) STORED,
    h text GENERATED ALWAYS AS (lower(b)) STORED
);
ALTER TABLE preserved DROP COLUMN a CASCADE;";
    let file = crate::codebase::postgres::extract_migration_facts(sql);
    let live = live_cols(&[&file]);
    assert!(!live["broken"].contains_key("g"));
    assert!(!live["broken"]["b"].is_primary_key);
    assert!(!live["chained"].contains_key("k"));
    assert!(!live["chained"]["b"].is_primary_key);
    assert!(!live["preserved"].contains_key("g"));
    assert!(live["preserved"]["b"].is_primary_key);
    let opts = super::super::super::compile::compile_options(&super::super::super::Options {
        functions: Some(vec!["lower".to_string()]),
        require_argument_is_primary_key: Some(true),
        ..Default::default()
    })
    .unwrap();
    let tracked: Vec<_> = super::tracked_columns(&live, &opts)
        .into_iter()
        .map(|item| (item.table, item.column))
        .collect();
    assert_eq!(tracked, vec![("preserved".to_string(), "h".to_string())]);
}

#[test]
fn replay_preserves_creation_namespace_cascade_and_bound_qualification() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-generated-column-predicates/unit-fixture/review-live-regressions.sql"
    ));
    let facts = crate::codebase::postgres::extract_migration_facts(sql);
    let live = live_cols(&[&facts]);
    assert!(live["items"]["g"].is_generated);
    assert!(!live["items"].contains_key("replacement"));
    assert_eq!(live["cascading"]["g"].generated_function_arg_columns, ["b"]);
    assert!(live["reverse_case"]["g"].is_generated);
    assert!(live["audit.reverse_case"]["other"].is_generated);
    assert!(live["public.qualified"]["g"].is_generated);
    assert!(live["public.qualified"].contains_key("another"));
    let opts = super::super::super::compile::compile_options(&super::super::super::Options {
        functions: Some(vec!["lower".to_string()]),
        require_argument_is_primary_key: Some(true),
        ..Default::default()
    })
    .unwrap();
    let tracked: Vec<_> = super::tracked_columns(&live, &opts)
        .into_iter()
        .map(|item| (item.table, item.column))
        .collect();
    assert_eq!(
        tracked,
        vec![
            ("audit.reverse_case".to_string(), "other".to_string()),
            ("cascading".to_string(), "g".to_string()),
            ("items".to_string(), "g".to_string()),
            ("qualified".to_string(), "g".to_string()),
            ("reverse_case".to_string(), "g".to_string()),
        ]
    );
}

#[test]
fn qualified_alter_identity_reaches_findings_and_verdicts() {
    let sql = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-cases/rules/postgres-generated-column-predicates/unit-fixture/review-live-regressions.sql"));
    let schema = crate::codebase::postgres::extract_migration_facts(sql);
    let statements = crate::codebase::postgres::extract_sql_statement_facts(sql);
    let live = live_cols(&[&schema]);
    let opts = super::super::super::compile::compile_options(&super::super::super::Options {
        functions: Some(vec!["lower".to_string()]),
        ..Default::default()
    })
    .unwrap();
    let tracked = super::tracked_columns(&live, &opts);
    let columns = super::column_index(&live);
    for select in &statements.selects[statements.selects.len() - 2..] {
        let findings = super::super::column_findings(
            "fixture.sql",
            &select.column_uses,
            &opts,
            &tracked,
            &columns,
        );
        assert_eq!(findings.len(), 1, "{findings:#?}");
        assert!(findings[0].message.contains("qualified.g"));
    }
    let verdict = super::super::verdicts::judge("where", &statements, &tracked, &columns);
    assert_eq!(
        verdict.status,
        crate::codebase::postgres::SqlVerdictStatus::Violation
    );
}

#[test]
fn same_line_drop_prevents_later_temporary_predicate_finding() {
    let sql = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-cases/rules/postgres-generated-column-predicates/fixture/review-followups/sql/temp-session.sql"));
    let schema = crate::codebase::postgres::extract_migration_facts(sql);
    let facts = crate::codebase::postgres::extract_sql_statement_facts(sql);
    let opts = super::super::super::compile::compile_options(&super::super::super::Options {
        functions: Some(vec!["lower".into()]),
        ..Default::default()
    })
    .unwrap();
    let live = live_cols(&[&schema]);
    let tracked = super::tracked_columns(&live, &opts);
    let columns = super::column_index(&live);
    let mut cursor = super::TemporaryCursor::with_permanent(Default::default(), &schema, &opts);
    let uses: Vec<_> = facts
        .selects
        .iter()
        .flat_map(|s| &s.column_uses)
        .filter(|u| u.line == 6)
        .collect();
    assert_eq!(uses.len(), 2);
    let counts: Vec<_> = uses
        .iter()
        .map(|u| {
            cursor.advance_before((u.line, u.position_column));
            let active = cursor.active_catalog();
            super::super::ownership::column_checks_active(
                "temp-session.sql",
                std::slice::from_ref(*u),
                &opts,
                &tracked,
                &columns,
                active,
                None,
            )
            .findings
            .len()
        })
        .collect();
    assert_eq!(counts, [1, 0]);
}

#[test]
fn temporary_relations_clear_between_schema_files() {
    let file_a = crate::codebase::postgres::extract_migration_facts(
        "CREATE TEMP TABLE items (id int);",
    );
    let file_b = crate::codebase::postgres::extract_migration_facts(
        "CREATE TABLE items (id int); ALTER TABLE items ADD COLUMN g int GENERATED ALWAYS AS (id + 1) STORED;",
    );
    let live = live_cols(&[&file_a, &file_b]);
    assert!(live["items"]["g"].is_generated);
}

#[test]
fn bare_extra_binds_to_unique_search_path_owner_and_leaves_ambiguous_names_unbound() {
    let unique = crate::codebase::postgres::extract_migration_facts(
        "SET search_path TO audit; CREATE TABLE items (id text, g text);",
    );
    let live = live_cols(&[&unique]);
    let build_opts = |functions| {
        super::super::super::compile::compile_options(&super::super::super::Options {
            functions,
            extra_generated_columns: vec![super::super::super::ExtraGeneratedColumn {
                table: "items".into(),
                column: "g".into(),
                source_column: "id".into(),
            }],
            ..Default::default()
        })
        .unwrap()
    };
    let opts = build_opts(None);
    let tracked = super::tracked_columns(&live, &opts);
    assert_eq!(tracked[0].identity, "audit.items");

    let ambiguous = crate::codebase::postgres::extract_migration_facts(
        "CREATE TABLE audit.items (id text, g text); CREATE TABLE billing.items (id text, g text);",
    );
    let live_ambig = live_cols(&[&ambiguous]);
    assert_eq!(super::tracked_columns(&live_ambig, &opts)[0].identity, "items");

    let qualified_public = crate::codebase::postgres::extract_migration_facts(
        "CREATE TABLE public.items (id text); CREATE TEMP TABLE items (id text);",
    );
    let live_public = live_cols(&[&qualified_public]);
    let public_tracked = super::tracked_columns(&live_public, &opts);
    assert_eq!(public_tracked[0].identity, "items");
    assert_eq!(public_tracked[0].unique_owner.as_deref(), Some("public.items"));
    let public_cols = super::column_index(&live_public).with_external_relations(&public_tracked);
    let hit_counts = |sql: &str, opts, tracked, cols, sp| {
        crate::codebase::postgres::extract_sql_statement_facts(sql)
            .selects
            .iter()
            .map(|s| {
                super::super::ownership::column_checks_active(
                    "q.sql",
                    &s.column_uses,
                    opts,
                    tracked,
                    cols,
                    None,
                    sp,
                )
                .findings
                .len()
            })
            .collect::<Vec<_>>()
    };
    let hits = hit_counts(
        "SELECT id FROM public.items WHERE g = 'x'; SELECT id FROM items WHERE g = 'x'; SELECT id FROM pg_temp.items WHERE g = 'x';",
        &opts,
        &public_tracked,
        &public_cols,
        None,
    );
    assert_eq!(hits, [1, 1, 0]);
    let single_q = crate::codebase::postgres::extract_sql_statement_facts(
        "SELECT id FROM public.items WHERE g = 'x';",
    );
    assert_eq!(
        super::super::verdicts::judge("where", &single_q, &public_tracked, &public_cols).status,
        crate::codebase::postgres::SqlVerdictStatus::Violation
    );

    let archive = crate::codebase::postgres::extract_migration_facts(
        "CREATE TABLE archive.items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);",
    );
    let archive_live = live_cols(&[&archive]);
    let mixed_opts = build_opts(Some(vec!["lower".into()]));
    let archive_tracked = super::tracked_columns(&archive_live, &mixed_opts);
    assert!(archive_tracked.iter().any(|item| item.identity == "items" && item.unique_owner.is_none()));
    let archive_cols = super::column_index(&archive_live).with_external_relations(&archive_tracked);
    let public_sp = no_mistakes_postgres_sql::types::SqlCreationNamespace::Single("public".into());
    assert_eq!(hit_counts("SELECT id FROM items WHERE g = 'x';", &mixed_opts, &archive_tracked, &archive_cols, Some(&public_sp)), [1]);
    let plain_archive = crate::codebase::postgres::extract_migration_facts("CREATE TABLE archive.items (id text, g text);");
    let plain_live = live_cols(&[&plain_archive]);
    assert_eq!(hit_counts("SELECT id FROM archive.items WHERE g = 'x';", &opts, &super::tracked_columns(&plain_live, &opts), &super::column_index(&plain_live), None), [0]);

    let temp_only = crate::codebase::postgres::extract_migration_facts(
        "CREATE TEMP TABLE items (id text, g text);",
    );
    let mut cursor = super::TemporaryCursor::with_permanent(Default::default(), &temp_only, &opts);
    cursor.advance_before((usize::MAX, usize::MAX));
    let active = cursor.active_catalog().unwrap();
    assert!(active.0.iter().all(|item| item.identity == "items"));
}

#[test]
fn unqualified_drop_does_not_remove_qualified_schema_table_without_namespace() {
    let sql = "\
CREATE TABLE audit.items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);
DROP TABLE IF EXISTS items;";
    let file = crate::codebase::postgres::extract_migration_facts(sql);
    let live = live_cols(&[&file]);
    assert!(live["audit.items"]["g"].is_generated);

    let qualified_drop = crate::codebase::postgres::extract_migration_facts(&format!(
        "{sql}\nDROP TABLE IF EXISTS audit.items;"
    ));
    assert!(!live_cols(&[&qualified_drop]).contains_key("audit.items"));
}

#[test]
fn ordered_guarded_create_checks_first_schema_not_public_fallback() {
    let sql = "\
CREATE TABLE public.other (id text);
SET search_path TO audit, public;
CREATE TABLE IF NOT EXISTS items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);";
    let file = crate::codebase::postgres::extract_migration_facts(sql);
    let live = live_cols(&[&file]);
    assert!(live["items"]["g"].is_generated);

    let qualified_existing = crate::codebase::postgres::extract_migration_facts(
        "CREATE TABLE items (id text PRIMARY KEY, g text);\n\
         SET search_path TO audit, public;\n\
         CREATE TABLE IF NOT EXISTS public.items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);",
    );
    let qualified_live = live_cols(&[&qualified_existing]);
    assert!(!qualified_live.contains_key("public.items"));
    assert!(!qualified_live["items"]["g"].is_generated);

    let namesake = crate::codebase::postgres::extract_migration_facts(
        "CREATE TABLE public.items (id text, g text);\n\
         SET search_path TO audit, public;\n\
         CREATE TABLE IF NOT EXISTS items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);",
    );
    assert!(!live_cols(&[&namesake]).contains_key("items"));

    let skipped = crate::codebase::postgres::extract_migration_facts(
        "CREATE TABLE audit.items (id text);\n\
         SET search_path TO audit, public;\n\
         CREATE TABLE IF NOT EXISTS items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);",
    );
    let skipped_live = live_cols(&[&skipped]);
    assert!(!skipped_live.contains_key("items"));

    let outside_path = crate::codebase::postgres::extract_migration_facts(
        "CREATE TABLE archive.items (id text);\n\
         SET search_path TO audit, public;\n\
         CREATE TABLE IF NOT EXISTS items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);",
    );
    let outside_live = live_cols(&[&outside_path]);
    assert!(outside_live["items"]["g"].is_generated);
    let opts = super::super::super::compile::compile_options(&super::super::super::Options {
        functions: Some(vec!["lower".into()]),
        ..Default::default()
    })
    .unwrap();
    let tracked = super::tracked_columns(&outside_live, &opts);
    let columns = super::column_index(&outside_live);
    let q = crate::codebase::postgres::extract_sql_statement_facts(
        "SELECT id FROM items WHERE g = 'x';",
    );
    let found = super::super::ownership::column_checks_active(
        "q.sql", &q.selects[0].column_uses, &opts, &tracked, &columns, None, None,
    );
    assert_eq!(found.findings.len(), 1);
}
