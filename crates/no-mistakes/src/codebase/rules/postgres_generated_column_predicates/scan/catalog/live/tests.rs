use super::super::super::super::compile::compile_options;
use super::super::super::super::Options;
use super::super::{column_index, tracked_columns, LiveColumns};
use super::{live_columns_and_temp_prefixes, LiveEntry, TemporaryCursor};
use super::super::super::ownership::column_checks_active;
use crate::codebase::postgres::{extract_migration_facts, extract_sql_statement_facts, SqlSchemaFileFacts};
use no_mistakes_postgres_sql::types::SqlCreationNamespace;

fn live_columns(schema: &[&SqlSchemaFileFacts]) -> LiveColumns {
    live_columns_and_temp_prefixes(schema).0
}

fn temp_cursor<'a>(
    schema: &[&'a SqlSchemaFileFacts],
    file: &'a SqlSchemaFileFacts,
    opts: &'a super::super::super::super::CompiledOptions,
) -> TemporaryCursor<'a> {
    let (_, mut prefixes) = live_columns_and_temp_prefixes(schema);
    let permanent: std::collections::BTreeMap<String, LiveEntry> =
        prefixes.remove(file.path.as_path()).unwrap_or_default();
    TemporaryCursor::with_permanent(permanent, file, opts)
}

#[test]
fn guarded_public_create_after_ambient_create_preserves_existing_table() {
    let sql = "\
CREATE TABLE items (
    id text PRIMARY KEY,
    g text GENERATED ALWAYS AS (lower(id)) STORED
);
SET search_path = public;
CREATE TABLE IF NOT EXISTS items (
    id text PRIMARY KEY,
    replacement text GENERATED ALWAYS AS (lower(id)) STORED
);";
    let file = extract_migration_facts(sql);
    let live = live_columns(&[&file]);
    assert!(live.contains_key("items"));
    assert!(!live.contains_key("public.items"));
    assert!(live["items"].contains_key("g"));
    assert!(!live["items"].contains_key("replacement"));
}

#[test]
fn temporary_cursor_honors_explicit_pg_temp_order_and_updates_incrementally() {
    let sql = "\
CREATE TABLE app.items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);
CREATE TEMP TABLE items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);
CREATE TEMP TABLE extra (id text PRIMARY KEY, h text GENERATED ALWAYS AS (lower(id)) STORED);
SET search_path TO app, pg_temp;
DROP TABLE items;
SELECT id FROM pg_temp.items WHERE g = 'x';
SELECT id FROM extra WHERE h = 'y';";
    let schema = extract_migration_facts(sql);
    let facts = extract_sql_statement_facts(sql);
    let opts = compile_options(&Options {
        functions: Some(vec!["lower".into()]),
        ..Default::default()
    })
    .unwrap();
    let live = live_columns(&[&schema]);
    let tracked = tracked_columns(&live, &opts);
    let columns = column_index(&live);
    let mut cursor = temp_cursor(&[&schema], &schema, &opts);
    let uses: Vec<_> = facts.selects.iter().flat_map(|s| &s.column_uses).collect();
    assert_eq!(uses.len(), 2);
    for use_ in uses {
        cursor.advance_before((use_.line, use_.position_column));
        let active = cursor.active_catalog();
        let search_path = schema.search_path_before((use_.line, use_.position_column));
        let checked = column_checks_active(
            "schema.sql",
            std::slice::from_ref(use_),
            &opts,
            &tracked,
            &columns,
            active,
            search_path,
        );
        assert_eq!(checked.findings.len(), 1, "{use_:?}");
    }
    assert_eq!(
        schema.search_path_before((6, 1)),
        Some(&SqlCreationNamespace::Ordered(vec![
            "app".to_string(),
            "pg_temp".to_string()
        ]))
    );
}

#[test]
fn temporary_cursor_retains_configured_extras_and_retires_dropped_permanent_namesakes() {
    let sql = "\
CREATE TABLE public.items (id text PRIMARY KEY, g text);
DROP TABLE items;
CREATE TEMP TABLE items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);
CREATE TABLE archive.items (id text PRIMARY KEY, g text);
SELECT id FROM pg_temp.items WHERE g = 'a';
SET search_path TO public, pg_temp, archive;
DROP TABLE items;
SELECT id FROM items WHERE g = 'b';";
    let schema = extract_migration_facts(sql);
    let facts = extract_sql_statement_facts(sql);
    let extra_sql = "CREATE TEMP TABLE extra_tbl (id text PRIMARY KEY, h text);\nSELECT id FROM pg_temp.extra_tbl WHERE h = 'c';";
    let extra_schema = extract_migration_facts(extra_sql);
    let extra_facts = extract_sql_statement_facts(extra_sql);
    let opts = compile_options(&Options {
        functions: Some(vec!["lower".into()]),
        extra_generated_columns: vec![super::super::super::super::ExtraGeneratedColumn {
            table: "pg_temp.extra_tbl".into(),
            column: "h".into(),
            source_column: "id".into(),
        }],
        ..Default::default()
    })
    .unwrap();
    let uses: Vec<_> = facts.selects.iter().flat_map(|s| &s.column_uses).collect();
    assert_eq!(uses.len(), 2);
    let mut cursor = temp_cursor(&[&schema], &schema, &opts);
    let live = live_columns(&[&schema]);
    let tracked = tracked_columns(&live, &opts);
    let columns = column_index(&live);
    for (idx, expected) in [(0usize, 1usize), (1usize, 0usize)] {
        let use_ = uses[idx];
        cursor.advance_before((use_.line, use_.position_column));
        let checked = column_checks_active(
            "schema.sql",
            std::slice::from_ref(use_),
            &opts,
            &tracked,
            &columns,
            cursor.active_catalog(),
            schema.search_path_before((use_.line, use_.position_column)),
        );
        assert_eq!(checked.findings.len(), expected, "idx {idx}: {:?}", checked.findings);
    }

    let mut extra_cursor = temp_cursor(&[&extra_schema], &extra_schema, &opts);
    let extra_use = &extra_facts.selects[0].column_uses[0];
    extra_cursor.advance_before((extra_use.line, extra_use.position_column));
    let extra_checked = column_checks_active(
        "extra.sql",
        std::slice::from_ref(extra_use),
        &opts,
        &tracked,
        &columns,
        extra_cursor.active_catalog(),
        None,
    );
    assert_eq!(extra_checked.findings.len(), 1);
}

#[test]
fn ordered_qualification_permanent_renames_and_multi_file_prefixes() {
    let qualified = extract_migration_facts(
        "CREATE SCHEMA app;\nSET search_path TO app, public;\nCREATE TABLE items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED, spare text);\nALTER TABLE app.items DROP COLUMN spare;",
    );
    let live = live_columns(&[&qualified]);
    assert!(live.contains_key("app.items"), "{:?}", live.keys().collect::<Vec<_>>());
    assert!(live["app.items"].contains_key("g"));
    assert!(live["app.items"].created_unqualified);

    let unrelated = extract_migration_facts(
        "SET search_path TO app, public;\nCREATE TABLE items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED, spare text);\nALTER TABLE archive.items DROP COLUMN spare;",
    );
    let live_unrelated = live_columns(&[&unrelated]);
    assert!(live_unrelated.contains_key("items"));
    assert!(!live_unrelated.contains_key("archive.items"));

    let rename_sql = "\
CREATE TABLE app.items (id text PRIMARY KEY);\n\
ALTER TABLE app.items RENAME TO retired;\n\
CREATE TEMP TABLE items (id text PRIMARY KEY);\n\
SET search_path TO app, pg_temp;\n\
ALTER TABLE items ADD COLUMN g text GENERATED ALWAYS AS (lower(id)) STORED;\n\
SELECT id FROM pg_temp.items WHERE g = 'x';";
    let rename_schema = extract_migration_facts(rename_sql);
    let rename_facts = extract_sql_statement_facts(rename_sql);
    let opts = compile_options(&Options {
        functions: Some(vec!["lower".into()]),
        ..Default::default()
    })
    .unwrap();
    let (rename_live, prefixes) = super::live_columns_and_temp_prefixes(&[&rename_schema]);
    let tracked = tracked_columns(&rename_live, &opts);
    let columns = column_index(&rename_live);
    let mut cursor = TemporaryCursor::with_permanent(
        prefixes.get(rename_schema.path.as_path()).cloned().unwrap_or_default(),
        &rename_schema,
        &opts,
    );
    let use_ = &rename_facts.selects[0].column_uses[0];
    cursor.advance_before((use_.line, use_.position_column));
    let checked = column_checks_active(
        "rename.sql",
        std::slice::from_ref(use_),
        &opts,
        &tracked,
        &columns,
        cursor.active_catalog(),
        rename_schema.search_path_before((use_.line, use_.position_column)),
    );
    assert_eq!(checked.findings.len(), 1);

    let keep_perm = "\
CREATE TABLE app.items (id text PRIMARY KEY, spare text);\n\
CREATE TEMP TABLE items (id text PRIMARY KEY, spare text);\n\
SET search_path TO app, pg_temp;\n\
ALTER TABLE items ADD COLUMN g text GENERATED ALWAYS AS (lower(id)) STORED;\n\
SELECT id FROM pg_temp.items WHERE g = 'x';";
    let keep_schema = extract_migration_facts(keep_perm);
    let keep_facts = extract_sql_statement_facts(keep_perm);
    let (keep_live, keep_prefixes) = super::live_columns_and_temp_prefixes(&[&keep_schema]);
    let mut keep_cursor = TemporaryCursor::with_permanent(
        keep_prefixes.get(keep_schema.path.as_path()).cloned().unwrap_or_default(),
        &keep_schema,
        &opts,
    );
    let keep_use = &keep_facts.selects[0].column_uses[0];
    keep_cursor.advance_before((keep_use.line, keep_use.position_column));
    let keep_checked = column_checks_active(
        "keep.sql",
        std::slice::from_ref(keep_use),
        &opts,
        &tracked_columns(&keep_live, &opts),
        &column_index(&keep_live),
        keep_cursor.active_catalog(),
        keep_schema.search_path_before((keep_use.line, keep_use.position_column)),
    );
    assert!(keep_checked.findings.is_empty());

    let mut file1 = extract_migration_facts("CREATE TABLE public.perm (id text PRIMARY KEY);\nCREATE TEMP TABLE t1 (id text);");
    file1.path = std::path::PathBuf::from("001.sql");
    let mut file2 = extract_migration_facts("CREATE TEMP TABLE t2 (id text);");
    file2.path = std::path::PathBuf::from("002.sql");
    let (_, multi_prefixes) = super::live_columns_and_temp_prefixes(&[&file1, &file2]);
    let p2 = &multi_prefixes[file2.path.as_path()];
    assert!(p2.contains_key("public.perm"));
    assert!(!p2.contains_key("pg_temp.t1"));

    let recreated_perm_sql = "\
CREATE TABLE app.items (id text PRIMARY KEY, g text);\n\
CREATE TEMP TABLE items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);\n\
SET search_path TO app, pg_temp;\n\
DROP TABLE items;\n\
CREATE TABLE app.items (id text PRIMARY KEY, g text);\n\
SELECT id FROM items WHERE g = 'x';\n\
DROP TABLE app.items;";
    let rec_schema = extract_migration_facts(recreated_perm_sql);
    let rec_facts = extract_sql_statement_facts(recreated_perm_sql);
    let (rec_live, rec_prefixes) = super::live_columns_and_temp_prefixes(&[&rec_schema]);
    let mut rec_cursor = TemporaryCursor::with_permanent(
        rec_prefixes.get(rec_schema.path.as_path()).cloned().unwrap_or_default(),
        &rec_schema,
        &opts,
    );
    let rec_use = &rec_facts.selects[0].column_uses[0];
    rec_cursor.advance_before((rec_use.line, rec_use.position_column));
    let rec_checked = column_checks_active(
        "recreated.sql",
        std::slice::from_ref(rec_use),
        &opts,
        &tracked_columns(&rec_live, &opts),
        &column_index(&rec_live),
        rec_cursor.active_catalog(),
        rec_schema.search_path_before((rec_use.line, rec_use.position_column)),
    );
    assert!(rec_checked.findings.is_empty(), "{:?}", rec_checked.findings);

    let unrec_sql = "\
CREATE TABLE app.items (id text PRIMARY KEY, g text);\n\
CREATE TEMP TABLE items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);\n\
SET search_path TO app, pg_temp;\n\
DROP TABLE items;\n\
SELECT id FROM items WHERE g = 'x';";
    let unrec_schema = extract_migration_facts(unrec_sql);
    let unrec_facts = extract_sql_statement_facts(unrec_sql);
    let (unrec_live, unrec_prefixes) = super::live_columns_and_temp_prefixes(&[&unrec_schema]);
    let mut unrec_cursor = TemporaryCursor::with_permanent(
        unrec_prefixes.get(unrec_schema.path.as_path()).cloned().unwrap_or_default(),
        &unrec_schema,
        &opts,
    );
    let unrec_use = &unrec_facts.selects[0].column_uses[0];
    unrec_cursor.advance_before((unrec_use.line, unrec_use.position_column));
    let unrec_checked = column_checks_active(
        "unrec.sql",
        std::slice::from_ref(unrec_use),
        &opts,
        &tracked_columns(&unrec_live, &opts),
        &column_index(&unrec_live),
        unrec_cursor.active_catalog(),
        unrec_schema.search_path_before((unrec_use.line, unrec_use.position_column)),
    );
    assert_eq!(unrec_checked.findings.len(), 1);
}

#[test]
fn round9_execute_order_qualified_rename_temp_commit_and_do_rollback() {
    let opts = compile_options(&Options {
        functions: Some(vec!["lower".into()]),
        ..Default::default()
    })
    .unwrap();

    let exec_sql = "\
CREATE TABLE public.items (id text PRIMARY KEY, g text);\n\
DO $$\n\
DECLARE ddl text := 'CREATE TABLE public.items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED)';\n\
BEGIN\n\
  DROP TABLE public.items;\n\
  EXECUTE ddl;\n\
END $$;\n";
    let exec_schema = extract_migration_facts(exec_sql);
    let exec_live = live_columns(&[&exec_schema]);
    assert!(exec_live
        .get("public.items")
        .and_then(|cols| cols.get("g"))
        .is_some_and(|col| col.is_generated));

    let qual_rename_sql = "\
SET search_path TO public;\n\
CREATE TABLE items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);\n\
ALTER TABLE public.items RENAME TO records;\n";
    let qual_live = live_columns(&[&extract_migration_facts(qual_rename_sql)]);
    assert!(qual_live.contains_key("public.records"));
    assert!(!qual_live.contains_key("items"));

    let quoted_dotted_sql = "\
CREATE TABLE \"public.items\" (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);\n\
ALTER TABLE IF EXISTS public.items RENAME TO records;\n";
    let quoted_live = live_columns(&[&extract_migration_facts(quoted_dotted_sql)]);
    assert!(quoted_live.contains_key("\"public.items\""));
    assert!(!quoted_live.contains_key("public.records"));
    assert!(!quoted_live.contains_key("records"));

    let temp_rename_sql = "\
BEGIN;\n\
CREATE TEMP TABLE old_items (id text PRIMARY KEY, g text) ON COMMIT DROP;\n\
ALTER TABLE pg_temp.old_items RENAME TO new_items;\n\
COMMIT;\n\
CREATE TEMP TABLE IF NOT EXISTS new_items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);\n\
SELECT id FROM new_items WHERE g = 'x';\n";
    let temp_schema = extract_migration_facts(temp_rename_sql);
    let temp_facts = extract_sql_statement_facts(temp_rename_sql);
    let (temp_live, temp_prefixes) = super::live_columns_and_temp_prefixes(&[&temp_schema]);
    let mut temp_cursor = TemporaryCursor::with_permanent(
        temp_prefixes.get(temp_schema.path.as_path()).cloned().unwrap_or_default(),
        &temp_schema,
        &opts,
    );
    let temp_use = &temp_facts.selects[0].column_uses[0];
    temp_cursor.advance_before((temp_use.line, temp_use.position_column));
    let temp_checked = column_checks_active(
        "temp_rename.sql",
        std::slice::from_ref(temp_use),
        &opts,
        &tracked_columns(&temp_live, &opts),
        &column_index(&temp_live),
        temp_cursor.active_catalog(),
        temp_schema.search_path_before((temp_use.line, temp_use.position_column)),
    );
    assert_eq!(temp_checked.findings.len(), 1);

    let rb_rename_sql = "\
CREATE TABLE public.items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);\n\
DO $$ BEGIN NULL; ALTER TABLE public.items RENAME TO discarded; ROLLBACK; END $$;\n";
    let rb_live = live_columns(&[&extract_migration_facts(rb_rename_sql)]);
    assert!(rb_live.contains_key("public.items"));
    assert!(!rb_live.contains_key("public.discarded"));
}

#[test]
fn generated_column_replay_respects_guards_temp_order_and_cascade() {
    let file = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-generated-replay/schema.sql"
    )));
    let live = live_columns(&[&file]);
    assert!(live["items"]["g"].is_generated);
    assert_eq!(live["items"].len(), 2);
    assert!(!live.contains_key("audit.items"));
    assert!(!live.contains_key("public.items"));
    assert_eq!(live["app.entries"].len(), 2);
    assert!(!live["app.entries"]["g"].is_generated);
    assert!(live["app.\"a.b\""]["normalized"].is_generated);
}

#[test]
fn generated_column_replay_does_not_infer_missing_peers_from_an_earlier_path() {
    let file = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-generated-replay/peers.sql"
    )));
    let live = live_columns(&[&file]);
    assert!(live["app.reset_peer"]["g"].is_generated);
    assert!(live["verified.first_peer"]["g"].is_generated);
    for key in ["public.dropped_path", "public.renamed_path"] {
        assert!(live[key]["g"].is_generated, "{key}");
    }
    assert!(!live.contains_key("public.first_peer"));
    assert!(live.contains_key("guarded_peer"));
    assert!(!live["public.guarded_peer"]["g"].is_generated);
}

#[test]
fn generated_column_bare_mutations_preserve_qualified_namesakes() {
    let file = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-generated-replay/bare.sql"
    )));
    let live = live_columns(&[&file]);
    assert!(!live["single_match"]["g"].is_generated);
    assert!(live["audit.single_match"]["g"].is_generated);
    assert!(!live["items"]["g"].is_generated);
    assert!(live["items"]["derived"].is_generated);
    assert!(!live["app.items"]["g"].is_generated);
    assert!(live["audit.items"]["g"].is_generated);
    assert!(!live.contains_key("retired"));
    assert!(live.contains_key("app.retired") && live.contains_key("audit.retired"));
}
