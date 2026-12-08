use super::round2_tests::replay_write_findings;
use std::path::PathBuf;

#[test]
fn round7_temp_incarnations_view_rewinds_and_same_line_drops() {
    let _ = super::scan;
    let do_exec_drop = replay_write_findings(
        Some(r#"{"formatVersion":2,"coverage":"complete","schema":"public","tables":{"public.items":{"columns":{"id":{"dataType":"integer","ordinalPosition":1},"g":{"dataType":"integer","ordinalPosition":2,"generated":"stored","generatedExpression":"id + 1"}}}}}"#),
        "SET search_path TO public;\nDO $$ BEGIN\n  EXECUTE 'CREATE TEMP TABLE items (id int) ON COMMIT DROP';\n  DROP TABLE items;\nEND $$;\nUPDATE public.items SET g = 1;\n",
    );
    assert_eq!(do_exec_drop, vec![(6, "g".to_string())]);

    let ordered_shadow_drop_absent = replay_write_findings(
        None,
        "BEGIN;\nCREATE TEMP TABLE items (id int) ON COMMIT DROP;\nSET search_path TO public, pg_temp;\nDROP TABLE items;\nCREATE TEMP TABLE IF NOT EXISTS items (id int, g int GENERATED ALWAYS AS (id + 1) STORED);\nCOMMIT;\nUPDATE pg_temp.items SET g = 1;\n",
    );
    assert_eq!(ordered_shadow_drop_absent, vec![(7, "g".to_string())]);

    let ordered_shadow_drop_present = replay_write_findings(
        Some(r#"{"formatVersion":2,"coverage":"complete","schema":"public","tables":{"public.items":{"columns":{"id":{"dataType":"integer","ordinalPosition":1}}}}}"#),
        "BEGIN;\nCREATE TEMP TABLE items (id int) ON COMMIT DROP;\nSET search_path TO public, pg_temp;\nDROP TABLE items;\nCREATE TEMP TABLE IF NOT EXISTS items (id int, g int GENERATED ALWAYS AS (id + 1) STORED);\nCOMMIT;\nUPDATE pg_temp.items SET g = 1;\n",
    );
    assert!(ordered_shadow_drop_present.is_empty(), "{ordered_shadow_drop_present:?}");

    let do_commit_recreate = replay_write_findings(
        None,
        "DO $$ BEGIN NULL;\n  CREATE TEMP TABLE t (id int, g int GENERATED ALWAYS AS (id + 1) STORED) ON COMMIT DROP;\n  COMMIT;\n  CREATE TEMP TABLE IF NOT EXISTS t (id int, g int GENERATED ALWAYS AS (id + 1) STORED);\nEND $$;\nINSERT INTO t (g) VALUES (1);\n",
    );
    assert_eq!(do_commit_recreate, vec![(6, "g".to_string())]);

    let guarded_rename_after_drop = replay_write_findings(
        Some(r#"{"formatVersion":2,"coverage":"complete","schema":"public","tables":{},"views":{"public.next":{"materialized":false,"definition":"SELECT 1"}}}"#),
        "CREATE TABLE IF NOT EXISTS public.next (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.next SET g = 2;\nDROP TABLE public.next;\nALTER VIEW IF EXISTS public.old RENAME TO next;\n",
    );
    assert_eq!(guarded_rename_after_drop, vec![(2, "g".to_string())]);

    let guarded_schema_after_drop = replay_write_findings(
        Some(r#"{"formatVersion":2,"coverage":"complete","schema":"public","tables":{},"views":{"archive.next":{"materialized":false,"definition":"SELECT 1"}}}"#),
        "CREATE TABLE IF NOT EXISTS archive.next (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE archive.next SET g = 2;\nDROP TABLE archive.next;\nALTER VIEW IF EXISTS public.next SET SCHEMA archive;\n",
    );
    assert_eq!(guarded_schema_after_drop, vec![(2, "g".to_string())]);

    let ordered_view_collision = replay_write_findings(
        Some(r#"{"formatVersion":2,"coverage":"complete","schema":"public","tables":{},"views":{"public.next":{"materialized":false,"definition":"SELECT 1"},"audit.next":{"materialized":false,"definition":"SELECT 1"}}}"#),
        "SET search_path TO public, audit;\nCREATE TABLE IF NOT EXISTS public.next (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.next SET g = 2;\nDROP TABLE public.next;\nALTER VIEW old RENAME TO next;\n",
    );
    assert_eq!(ordered_view_collision, vec![(3, "g".to_string())]);

    let ordered_bare_drop_collision = replay_write_findings(
        Some(r#"{"formatVersion":2,"coverage":"complete","schema":"public","tables":{},"views":{"public.next":{"materialized":false,"definition":"SELECT 1"},"audit.next":{"materialized":false,"definition":"SELECT 1"}}}"#),
        "SET search_path TO public, audit;\nCREATE TABLE IF NOT EXISTS public.next (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.next SET g = 2;\nDROP TABLE next;\nALTER VIEW old RENAME TO next;\n",
    );
    assert_eq!(ordered_bare_drop_collision, vec![(3, "g".to_string())]);

    let ambiguous_view_collision = replay_write_findings(
        Some(r#"{"formatVersion":2,"coverage":"complete","schema":"public","tables":{},"views":{"public.next":{"materialized":false,"definition":"SELECT 1"},"audit.next":{"materialized":false,"definition":"SELECT 1"}}}"#),
        "SET search_path TO audit, public;\nCREATE TABLE IF NOT EXISTS public.next (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.next SET g = 2;\nDROP TABLE next;\nALTER VIEW old RENAME TO next;\n",
    );
    assert_eq!(
        ambiguous_view_collision,
        vec![(3, "unanalyzable".to_string())]
    );

    let same_line_drop_view = replay_write_findings(
        Some(r#"{"formatVersion":2,"coverage":"complete","schema":"public","tables":{},"views":{"public.items":{"materialized":false,"definition":"SELECT 1"}}}"#),
        "DROP VIEW public.items; CREATE TABLE IF NOT EXISTS public.items (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED); UPDATE public.items SET g = 3;\n",
    );
    assert_eq!(same_line_drop_view, vec![(1, "g".to_string())]);
}

#[test]
fn round8_view_rewinds_unresolved_add_retirements_and_scoped_views() {
    let guarded_rename_after_bare_drop = replay_write_findings(
        Some(r#"{"formatVersion":2,"coverage":"complete","schema":"public","tables":{},"views":{"public.new_v":{"materialized":false,"definition":"SELECT 1"}}}"#),
        "SET search_path TO public, archive;\nCREATE TABLE IF NOT EXISTS public.old_v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.old_v SET g = 1;\nDROP TABLE old_v;\nALTER VIEW IF EXISTS public.old_v RENAME TO new_v;\n",
    );
    assert_eq!(guarded_rename_after_bare_drop, vec![(3, "g".to_string())]);

    let ordered_create_drop_view = replay_write_findings(
        None,
        "SET search_path TO public, audit;\nCREATE VIEW v AS SELECT 1;\nDROP VIEW v;\nCREATE TABLE IF NOT EXISTS public.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.v SET g = 2;\n",
    );
    assert_eq!(ordered_create_drop_view, vec![(5, "g".to_string())]);

    let ordered_drop_baseline_view = replay_write_findings(
        Some(r#"{"formatVersion":2,"coverage":"complete","schema":"public","tables":{},"views":{}}"#),
        "SET search_path TO app, public;\nDROP VIEW v;\nCREATE TABLE IF NOT EXISTS app.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nINSERT INTO app.v (id) VALUES (1);\nDROP TABLE app.v;\n",
    );
    assert!(
        ordered_drop_baseline_view.is_empty(),
        "{ordered_drop_baseline_view:?}"
    );

    let settled_ordinary_add = replay_write_findings(
        Some(r#"{"formatVersion":2,"coverage":"complete","tables":{"public.items":{"columns":{"id":{"dataType":"integer","ordinalPosition":1},"g":{"dataType":"integer","ordinalPosition":2}}}}}"#),
        "SET search_path TO \"$user\", public;\nALTER TABLE items ADD COLUMN g integer GENERATED ALWAYS AS (id + 1) STORED;\nALTER TABLE public.items ADD COLUMN g integer;\nUPDATE public.items SET g = 1;\n",
    );
    assert!(settled_ordinary_add.is_empty(), "{settled_ordinary_add:?}");

    let guarded_add_keeps_uncertainty = replay_write_findings(
        Some(r#"{"formatVersion":2,"coverage":"complete","tables":{"public.items":{"columns":{"id":{"dataType":"integer","ordinalPosition":1},"g":{"dataType":"integer","ordinalPosition":2}}}}}"#),
        "SET search_path TO \"$user\", public;\nALTER TABLE items ADD COLUMN g integer GENERATED ALWAYS AS (id + 1) STORED;\nALTER TABLE public.items ADD COLUMN IF NOT EXISTS g integer;\nUPDATE public.items SET g = 1;\n",
    );
    assert_eq!(
        guarded_add_keeps_uncertainty,
        vec![(4, "unanalyzable".to_string())]
    );

    let updatable_view_shadows_table = replay_write_findings(
        Some(r#"{"formatVersion":2,"coverage":"complete","tables":{"public.t":{"columns":{"id":{"dataType":"integer","ordinalPosition":1},"g":{"dataType":"integer","ordinalPosition":2,"generated":"stored","generatedExpression":"id + 1"}}}},"views":{"audit.t":{"materialized":false,"definition":"SELECT 1"}}}"#),
        "SET search_path TO audit, public;\nUPDATE t SET g = 2;\nUPDATE public.t SET g = 2;\n",
    );
    assert_eq!(updatable_view_shadows_table, vec![(3, "g".to_string())]);

    use crate::codebase::postgres::{extract_migration_facts, extract_sql_statement_facts};
    use crate::codebase::rules::postgres_no_generated_column_writes::{compile_options, Options};
    let mut f1 = extract_migration_facts(
        "CREATE TEMP TABLE t (id int, g int GENERATED ALWAYS AS (id + 1) STORED);",
    );
    f1.path = PathBuf::from("001.sql");
    let sql2 = "BEGIN;\nCREATE TEMP TABLE IF NOT EXISTS t (id int) ON COMMIT DROP;\nCOMMIT;\nUPDATE t SET g = 1;\n";
    let mut f2 = extract_migration_facts(sql2);
    f2.path = PathBuf::from("002.sql");
    let schema = [&f1, &f2];
    let opts = compile_options(&Options::default()).unwrap();
    let stmt2 = extract_sql_statement_facts(sql2);
    let baseline = super::super::catalog::LiveTables::default();
    let snaps = super::history::snapshots(
        &schema,
        &f2,
        std::slice::from_ref(&stmt2),
        &opts,
        &baseline,
    );
    let mut findings = crate::codebase::rules::PostgresFindings::default();
    let uncertainty = super::positional::PositionalUncertainty::Report;
    let lookup = |line: usize, column: usize| {
        &snaps[&super::history::snapshot_key(&f2, line, column)]
    };
    super::extend_writes(
        &mut findings,
        "002.sql",
        &[stmt2],
        &mut crate::codebase::rules::VariantFindingDedup::default(),
        &lookup,
        &super::positional::WriteScan {
            source: Some(sql2),
            anchors: &[],
            uncertainty: &uncertainty,
        },
    );
    let cross_file_temps: Vec<_> = findings
        .finish()
        .into_iter()
        .map(|f| (f.line, f.target.unwrap_or_default()))
        .collect();
    assert_eq!(cross_file_temps, vec![(4, "g".to_string())]);
}
