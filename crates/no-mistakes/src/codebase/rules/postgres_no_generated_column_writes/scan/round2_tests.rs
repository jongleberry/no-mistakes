use std::path::PathBuf;

pub(super) fn replay_write_findings(catalog_json: Option<&str>, sql: &str) -> Vec<(usize, String)> {
    let _ = super::scan;
    use crate::codebase::postgres::{
        extract_migration_facts, extract_sql_statement_facts, SchemaCatalog,
    };
    use crate::codebase::rules::postgres_no_generated_column_writes::{
        catalog, compile_options, Options,
    };
    let mut migration = extract_migration_facts(sql);
    migration.path = PathBuf::from("migration.sql");
    let schema = [&migration];
    let parsed = catalog_json.map(|json| SchemaCatalog::from_json(json).unwrap());
    let baseline = parsed
        .as_ref()
        .map(|parsed| catalog::before_migrations(parsed, &schema).unwrap())
        .unwrap_or_default();
    let options = compile_options(&Options::default()).unwrap();
    let statement = extract_sql_statement_facts(sql);
    let snapshots = super::history::snapshots(
        &schema,
        &migration,
        std::slice::from_ref(&statement),
        &options,
        &baseline,
    );
    let mut findings = crate::codebase::rules::PostgresFindings::default();
    let uncertainty = super::positional::PositionalUncertainty::Report;
    let lookup = |line: usize, column: usize| {
        &snapshots[&super::history::snapshot_key(&migration, line, column)]
    };
    super::extend_writes(
        &mut findings,
        "migration.sql",
        &[statement],
        &mut crate::codebase::rules::VariantFindingDedup::default(),
        &lookup,
        &super::positional::WriteScan {
            source: Some(sql),
            anchors: &[],
            uncertainty: &uncertainty,
        },
    );
    findings
        .finish()
        .into_iter()
        .map(|f| (f.line, f.target.unwrap_or_default()))
        .collect()
}

#[test]
fn round2_view_lifecycle_and_quoted_column_retirement_regressions() {
    let renamed_view = replay_write_findings(
        Some(r#"{"formatVersion":2,"coverage":"complete","schema":"public","tables":{},"views":{"public.items":{"materialized":false,"definition":"SELECT 1"}}}"#),
        "CREATE TABLE IF NOT EXISTS public.items (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.items SET g = 1;\nDROP TABLE public.items;\nALTER VIEW public.items_view RENAME TO items;\n",
    );
    assert_eq!(renamed_view, vec![(2, "g".to_string())]);

    let replace_view = replay_write_findings(
        Some(r#"{"formatVersion":2,"coverage":"complete","schema":"public","tables":{},"views":{"public.v":{"materialized":false,"definition":"SELECT 1"}}}"#),
        "CREATE TABLE IF NOT EXISTS public.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.v SET g = 1;\nCREATE OR REPLACE VIEW public.v AS SELECT 2;\n",
    );
    assert!(replace_view.is_empty(), "{replace_view:?}");

    let same_line_view = replay_write_findings(
        None,
        "CREATE VIEW public.v AS SELECT 1; CREATE TABLE IF NOT EXISTS public.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED); UPDATE public.v SET g = 1;",
    );
    assert!(same_line_view.is_empty(), "{same_line_view:?}");

    let out_of_path_drop = replay_write_findings(
        Some(r#"{"formatVersion":2,"coverage":"complete","schema":"public","tables":{},"views":{"legacy.v":{"materialized":false,"definition":"SELECT 1"}}}"#),
        "SET search_path TO app;\nDROP VIEW IF EXISTS v;\nCREATE TABLE IF NOT EXISTS legacy.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE legacy.v SET g = 1;\n",
    );
    assert!(out_of_path_drop.is_empty(), "{out_of_path_drop:?}");

    let quoted_drop = replay_write_findings(
        None,
        "CREATE TABLE app.items (id integer);\nSET search_path TO \"$user\", app;\nALTER TABLE items ADD COLUMN g integer GENERATED ALWAYS AS (id + 1) STORED;\nALTER TABLE app.items DROP COLUMN \"G\";\nUPDATE app.items SET g = 1;\n",
    );
    assert_eq!(quoted_drop, vec![(5, "unanalyzable".to_string())]);

    let dynamic_alter = replay_write_findings(
        None,
        "CREATE TABLE public.items (id integer, g integer);\nCREATE TABLE audit.items (id integer);\nSET search_path TO public;\nDO $$\nDECLARE cmd text := 'SET search_path TO audit; ALTER TABLE items ADD COLUMN g integer GENERATED ALWAYS AS (id + 1) STORED';\nBEGIN\n  EXECUTE cmd;\nEND $$;\nUPDATE public.items SET g = 1;\nUPDATE audit.items SET g = 1;\n",
    );
    assert_eq!(dynamic_alter, vec![(10, "g".to_string())]);

    let temp_shadow = replay_write_findings(
        None,
        "SET search_path TO \"$user\", app;\nALTER TABLE items ADD COLUMN g integer GENERATED ALWAYS AS (id + 1) STORED;\nSET search_path TO DEFAULT;\nCREATE TEMP TABLE items (id integer);\nUPDATE items SET g = 1;\n",
    );
    assert!(temp_shadow.is_empty(), "{temp_shadow:?}");

    let temp_view_drop = replay_write_findings(
        None,
        "SET search_path TO public;\nCREATE TEMP VIEW v AS SELECT 1;\nDROP VIEW v;\nCREATE TABLE IF NOT EXISTS public.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.v SET g = 1;\nDROP TABLE public.v;\n",
    );
    assert_eq!(temp_view_drop, vec![(5, "g".to_string())]);

    let missing_move = replay_write_findings(
        Some(r#"{"formatVersion":2,"coverage":"complete","schema":"public","tables":{},"views":{"public.v":{"materialized":false,"definition":"SELECT 1"}}}"#),
        "CREATE TABLE IF NOT EXISTS public.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.v SET g = 1;\nALTER VIEW IF EXISTS public.missing RENAME TO v;\n",
    );
    assert!(missing_move.is_empty(), "{missing_move:?}");

    let dynamic_view_path = replay_write_findings(
        None,
        "SET search_path TO public;\nSET search_path TO audit;\nDO $$\nDECLARE cmd text := 'CREATE VIEW v AS SELECT 1 AS id, 2 AS g';\nBEGIN\n  SET search_path TO public;\n  EXECUTE cmd;\nEND $$;\nCREATE TABLE IF NOT EXISTS public.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.v SET g = 1;\n",
    );
    assert!(dynamic_view_path.is_empty(), "{dynamic_view_path:?}");

    let on_commit_drop_unresolved = replay_write_findings(
        None,
        "CREATE TABLE public.items (id integer);\nSET search_path TO \"$user\", public;\nALTER TABLE items ADD COLUMN g integer GENERATED ALWAYS AS (id + 1) STORED;\nRESET search_path;\nBEGIN;\nCREATE TEMP TABLE items (id integer, g integer) ON COMMIT DROP;\nINSERT INTO items (id, g) VALUES (1, 2);\nCOMMIT;\nUPDATE items SET g = 1;\n",
    );
    assert_eq!(
        on_commit_drop_unresolved,
        vec![(9, "unanalyzable".to_string())]
    );

    let pre_existing_guarded_rename = replay_write_findings(
        Some(r#"{"formatVersion":2,"coverage":"complete","schema":"public","tables":{},"views":{"public.new_v":{"materialized":false,"definition":"SELECT 1"}}}"#),
        "CREATE TABLE IF NOT EXISTS public.old_v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.old_v SET g = 1;\nALTER VIEW IF EXISTS public.old_v RENAME TO new_v;\n",
    );
    assert!(pre_existing_guarded_rename.is_empty(), "{pre_existing_guarded_rename:?}");

    let pre_existing_guarded_schema = replay_write_findings(
        Some(r#"{"formatVersion":2,"coverage":"complete","schema":"public","tables":{},"views":{"archive.v":{"materialized":false,"definition":"SELECT 1"}}}"#),
        "CREATE TABLE IF NOT EXISTS public.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.v SET g = 1;\nALTER VIEW IF EXISTS public.v SET SCHEMA archive;\n",
    );
    assert!(pre_existing_guarded_schema.is_empty(), "{pre_existing_guarded_schema:?}");

    let ordered_pg_temp_rename_public_first = replay_write_findings(
        Some(r#"{"formatVersion":2,"coverage":"complete","schema":"public","tables":{},"views":{"public.renamed_v":{"materialized":false,"definition":"SELECT 1"}}}"#),
        "SET search_path TO public, pg_temp;\nCREATE TEMP VIEW v AS SELECT 1;\nCREATE TABLE IF NOT EXISTS public.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.v SET g = 1;\nALTER VIEW v RENAME TO renamed_v;\n",
    );
    assert!(
        ordered_pg_temp_rename_public_first.is_empty(),
        "{ordered_pg_temp_rename_public_first:?}"
    );

    let ordered_pg_temp_first = replay_write_findings(
        Some(r#"{"formatVersion":2,"coverage":"complete","schema":"public","tables":{},"views":{"public.renamed_v":{"materialized":false,"definition":"SELECT 1"}}}"#),
        "SET search_path TO pg_temp, public;\nCREATE TEMP VIEW v AS SELECT 1;\nCREATE TABLE IF NOT EXISTS public.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.v SET g = 1;\nALTER VIEW v RENAME TO renamed_v;\n",
    );
    assert_eq!(ordered_pg_temp_first, vec![(4, "g".to_string())]);

    let drop_then_replace_view = replay_write_findings(
        Some(r#"{"formatVersion":2,"coverage":"complete","schema":"public","tables":{},"views":{"public.v":{"materialized":false,"definition":"SELECT 1"}}}"#),
        "CREATE TABLE IF NOT EXISTS public.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.v SET g = 2;\nDROP TABLE public.v;\nCREATE OR REPLACE VIEW public.v AS SELECT 1 AS id;\n",
    );
    assert_eq!(drop_then_replace_view, vec![(2, "g".to_string())]);

    let sibling_subquery_set_config = replay_write_findings(
        Some(r#"{"formatVersion":2,"coverage":"complete","tables":{"public.items":{"columns":{"id":{"dataType":"integer","ordinalPosition":1},"g":{"dataType":"integer","ordinalPosition":2}}},"audit.items":{"columns":{"id":{"dataType":"integer","ordinalPosition":1},"g":{"dataType":"integer","ordinalPosition":2,"generated":"stored","generatedExpression":"id + 1"}}}}}"#),
        "SET search_path TO public;\nSELECT set_config('search_path', 'public', TRUE::boolean), (SELECT set_config('search_path', 'audit', false));\nUPDATE items SET g = 1;\n",
    );
    assert_eq!(
        sibling_subquery_set_config,
        vec![(3, "unanalyzable".to_string())]
    );
}
