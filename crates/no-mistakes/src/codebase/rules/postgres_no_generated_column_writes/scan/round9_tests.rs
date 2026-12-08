use super::round2_tests::replay_write_findings;

#[test]
fn round9_view_candidates_and_do_rollback_snapshots() {
    let _ = super::scan;
    let surviving_view = replay_write_findings(
        None,
        "SET search_path TO app, public;\nCREATE VIEW v AS SELECT 1 AS id, 2 AS g;\nDROP VIEW IF EXISTS public.v;\nCREATE TABLE IF NOT EXISTS app.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE app.v SET g = 1;\n",
    );
    assert_eq!(surviving_view, vec![(5, "unanalyzable".to_string())]);

    let renamed_candidates = replay_write_findings(
        None,
        "SET search_path TO app, public;\nCREATE VIEW v AS SELECT 1 AS id;\nALTER VIEW v RENAME TO w;\nCREATE TABLE IF NOT EXISTS archive.w (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE archive.w SET g = 1;\n",
    );
    assert_eq!(renamed_candidates, vec![(5, "g".to_string())]);

    let do_rollback_writes = replay_write_findings(
        None,
        "CREATE TABLE public.items (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nDO $$\nBEGIN\n  DROP TABLE public.items;\n  CREATE TABLE public.items (id integer, g integer);\n  UPDATE public.items SET g = 1;\n  ROLLBACK;\nEND $$;\nUPDATE public.items SET g = 1;\n",
    );
    assert_eq!(do_rollback_writes, vec![(9, "g".to_string())]);

    let coderabbit_same_name = replay_write_findings(
        None,
        "CREATE VIEW audit.v AS SELECT 1;\nSET search_path TO public, audit;\nCREATE VIEW v AS SELECT 1;\nDROP VIEW v;\nCREATE TABLE IF NOT EXISTS public.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.v SET g = 2;\n",
    );
    assert_eq!(coderabbit_same_name, vec![(6, "g".to_string())]);

    let audit_stays_protected = replay_write_findings(
        None,
        "CREATE VIEW audit.v AS SELECT 1;\nSET search_path TO public, audit;\nCREATE VIEW v AS SELECT 1;\nDROP VIEW v;\nCREATE TABLE IF NOT EXISTS audit.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE audit.v SET g = 2;\n",
    );
    assert!(audit_stays_protected.is_empty(), "{audit_stays_protected:?}");

    let replace_same_name = replay_write_findings(
        None,
        "CREATE VIEW audit.v AS SELECT 1;\nSET search_path TO public, audit;\nCREATE OR REPLACE VIEW v AS SELECT 1;\nDROP VIEW v;\nCREATE TABLE IF NOT EXISTS public.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.v SET g = 2;\n",
    );
    assert_eq!(replace_same_name, vec![(6, "g".to_string())]);

    let three_schema_same_name = replay_write_findings(
        None,
        "CREATE VIEW audit.v AS SELECT 1;\nSET search_path TO app, public, audit;\nCREATE VIEW v AS SELECT 1;\nDROP VIEW v;\nCREATE TABLE IF NOT EXISTS public.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.v SET g = 2;\n",
    );
    assert_eq!(three_schema_same_name, vec![(6, "g".to_string())]);

    let quoted_schema_drop = replay_write_findings(
        None,
        "CREATE VIEW \"Audit\".v AS SELECT 1;\nSET search_path TO \"Audit\", public;\nDROP VIEW v;\nCREATE TABLE IF NOT EXISTS \"Audit\".v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE \"Audit\".v SET g = 2;\n",
    );
    assert_eq!(quoted_schema_drop, vec![(5, "g".to_string())]);

    let temp_seeded_view = replay_write_findings(
        None,
        "CREATE TEMP TABLE seed (id integer);\nSET search_path TO pg_temp, public;\nCREATE VIEW v AS SELECT 1;\nCREATE TABLE IF NOT EXISTS public.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.v SET g = 2;\n",
    );
    assert_eq!(temp_seeded_view, vec![(5, "g".to_string())]);

    let temp_uncertain_view = replay_write_findings(
        None,
        "SET search_path TO pg_temp, public;\nCREATE VIEW v AS SELECT 1;\nCREATE TABLE IF NOT EXISTS public.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.v SET g = 2;\n",
    );
    assert_eq!(temp_uncertain_view, vec![(4, "unanalyzable".to_string())]);
}

#[test]
fn round12_pg_temp_ordered_view_baseline_precedence_and_discard() {
    let baseline_json = Some(
        r#"{"formatVersion":2,"coverage":"complete","schema":"public","tables":{},"views":{"public.v":{"materialized":false,"definition":"SELECT 1"}}}"#,
    );
    let temp_first_preserves_baseline = replay_write_findings(
        baseline_json,
        "CREATE TEMP TABLE seed (id int);\nSET search_path TO pg_temp, public;\nCREATE VIEW v AS SELECT 1;\nCREATE TABLE IF NOT EXISTS public.v (id int, g int GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.v SET g = 1;\n",
    );
    assert!(
        temp_first_preserves_baseline.is_empty(),
        "{temp_first_preserves_baseline:?}"
    );

    let temp_first_after_drop_preserves_baseline = replay_write_findings(
        baseline_json,
        "CREATE TEMP TABLE seed (id int);\nDROP TABLE seed;\nSET search_path TO pg_temp, public;\nCREATE VIEW v AS SELECT 1;\nCREATE TABLE IF NOT EXISTS public.v (id int, g int GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.v SET g = 1;\n",
    );
    assert!(
        temp_first_after_drop_preserves_baseline.is_empty(),
        "{temp_first_after_drop_preserves_baseline:?}"
    );

    let later_temp_does_not_obscure_public_view = replay_write_findings(
        None,
        "CREATE TEMP TABLE seed (id int);\nSET search_path TO public, pg_temp;\nCREATE VIEW v AS SELECT 1;\nCREATE TABLE IF NOT EXISTS public.v (id int, g int GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.v SET g = 1;\n",
    );
    assert!(
        later_temp_does_not_obscure_public_view.is_empty(),
        "{later_temp_does_not_obscure_public_view:?}"
    );

    let discard_temp_unshadows_table = replay_write_findings(
        None,
        "CREATE TABLE public.v (id int, g int GENERATED ALWAYS AS (id + 1) STORED);\nCREATE TEMP TABLE seed (id int);\nSET search_path TO pg_temp, public;\nCREATE VIEW v AS SELECT 1;\nDISCARD TEMP;\nUPDATE v SET g = 1;\n",
    );
    assert_eq!(discard_temp_unshadows_table, vec![(6, "g".to_string())]);

    let discard_all_unshadows_table = replay_write_findings(
        None,
        "CREATE TABLE public.v (id int, g int GENERATED ALWAYS AS (id + 1) STORED);\nCREATE TEMP TABLE seed (id int);\nSET search_path TO pg_temp, public;\nCREATE VIEW v AS SELECT 1;\nDISCARD ALL;\nUPDATE v SET g = 1;\n",
    );
    assert_eq!(discard_all_unshadows_table, vec![(6, "g".to_string())]);

    let temp_dep_qualified = replay_write_findings(
        None,
        "CREATE TEMP TABLE seed (id int);\nSET search_path TO public, pg_temp;\nCREATE VIEW v AS SELECT id FROM pg_temp.seed;\nCREATE TABLE IF NOT EXISTS public.v (id int, g int GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.v SET g = 1;\n",
    );
    assert_eq!(temp_dep_qualified, vec![(5, "g".to_string())]);

    let temp_dep_unqualified_ordered = replay_write_findings(
        None,
        "CREATE TEMP TABLE seed (id int);\nSET search_path TO public, pg_temp;\nCREATE VIEW v AS SELECT id FROM seed;\nCREATE TABLE IF NOT EXISTS public.v (id int, g int GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.v SET g = 1;\n",
    );
    assert_eq!(
        temp_dep_unqualified_ordered,
        vec![(5, "unanalyzable".to_string())]
    );

    let temp_dep_unqualified_ambient = replay_write_findings(
        None,
        "CREATE TEMP TABLE seed (id int);\nSET search_path TO public;\nCREATE VIEW v AS SELECT id FROM seed;\nCREATE TABLE IF NOT EXISTS public.v (id int, g int GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.v SET g = 1;\n",
    );
    assert_eq!(temp_dep_unqualified_ambient, vec![(5, "g".to_string())]);

    let temp_dep_preserves_baseline = replay_write_findings(
        baseline_json,
        "CREATE TEMP TABLE seed (id int);\nSET search_path TO public, pg_temp;\nCREATE VIEW v AS SELECT id FROM pg_temp.seed;\nCREATE TABLE IF NOT EXISTS public.v (id int, g int GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.v SET g = 1;\n",
    );
    assert!(
        temp_dep_preserves_baseline.is_empty(),
        "{temp_dep_preserves_baseline:?}"
    );

    let merged_view_candidates = replay_write_findings(
        None,
        "SET search_path TO audit, archive;\nCREATE VIEW v AS SELECT 1 AS id, 2 AS g;\nCREATE TEMP TABLE seed (id int);\nSET search_path TO public, pg_temp;\nCREATE VIEW v AS SELECT id FROM seed;\nCREATE TABLE IF NOT EXISTS audit.v (id int, g int GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE audit.v SET g = 1;\n",
    );
    assert_eq!(merged_view_candidates, vec![(7, "unanalyzable".to_string())]);

    let replace_baseline_json = Some(
        r#"{"formatVersion":2,"coverage":"complete","schema":"public","tables":{"public.seed":{"columns":{"id":{"dataType":"integer","ordinalPosition":1},"g":{"dataType":"integer","ordinalPosition":2}}}},"views":{"public.v":{"materialized":false,"definition":"SELECT id, g FROM public.seed"}}}"#,
    );
    let replace_uses_baseline_source = replay_write_findings(
        replace_baseline_json,
        "CREATE TEMP TABLE seed (id int, g int);\nSET search_path TO public, pg_temp;\nCREATE TABLE IF NOT EXISTS public.v (id int, g int GENERATED ALWAYS AS (id + 1) STORED);\nUPDATE public.v SET g = 1;\nCREATE OR REPLACE VIEW v AS SELECT id, g FROM seed;\n",
    );
    assert!(
        replace_uses_baseline_source.is_empty(),
        "{replace_uses_baseline_source:?}"
    );
}
