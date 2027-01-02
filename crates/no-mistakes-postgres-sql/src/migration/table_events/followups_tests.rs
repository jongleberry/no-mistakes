use super::super::extract_migration_facts;
use super::*;
use crate::types::SqlCreationNamespace;

#[test]
fn explain_and_view_set_config_do_not_erase_search_path_and_rollback_reverts_execute_path() {
    let sql = "\
SET search_path TO audit;
EXPLAIN SELECT set_config('search_path', 'public', false);
CREATE VIEW v AS SELECT set_config('search_path', 'public', false);
CREATE TABLE kept_after_explain (id int);
BEGIN;
DO $$ BEGIN EXECUTE 'SET search_path TO extra'; END $$;
ROLLBACK;
CREATE TABLE after_rollback (id int);";
    let facts = extract_migration_facts(sql);
    let namespaces: Vec<_> = facts
        .table_events
        .iter()
        .filter_map(|event| match event {
            SqlTableSchemaEvent::Create {
                unqualified_table,
                creation_namespace,
                ..
            } => Some((unqualified_table.as_str(), creation_namespace.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(
        namespaces,
        [
            (
                "kept_after_explain",
                SqlCreationNamespace::Single("audit".to_string())
            ),
            (
                "after_rollback",
                SqlCreationNamespace::Single("audit".to_string())
            ),
        ]
    );
    assert_eq!(
        facts.search_path_before((8, 1)),
        Some(&SqlCreationNamespace::Single("audit".to_string()))
    );
    let last_ns = |sql: &str| {
        extract_migration_facts(sql)
            .table_events
            .into_iter()
            .filter_map(|e| match e {
                SqlTableSchemaEvent::Create {
                    creation_namespace, ..
                } => Some(creation_namespace),
                _ => None,
            })
            .next_back()
    };
    for sql in [
        "SET search_path TO audit;\nEXPLAIN ANALYZE SELECT set_config('search_path', 'public', false);\nCREATE TABLE after_analyze (id int);",
        "SET search_path TO audit;\nEXPLAIN ANALYSE SELECT set_config('search_path', 'public', false);\nCREATE TABLE after_analyze (id int);",
        "SET search_path TO audit;\nEXPLAIN (ANALYZE) SELECT set_config('search_path', 'public', false);\nCREATE TABLE after_analyze (id int);",
        "SET search_path TO audit;\nEXPLAIN (ANALYSE) SELECT set_config('search_path', 'public', false);\nCREATE TABLE after_analyze (id int);",
    ] {
        assert_eq!(last_ns(sql), Some(SqlCreationNamespace::Single("public".into())), "{sql}");
    }
    assert_eq!(
        last_ns("SET search_path TO audit;\nEXPLAIN (ANALYSE false) SELECT set_config('search_path', 'public', false);\nCREATE TABLE after_disabled (id int);"),
        Some(SqlCreationNamespace::Single("audit".into()))
    );
    assert_eq!(
        last_ns("SET search_path TO audit;\nEXPLAIN (ANALYZE, RANGE_TABLE) SELECT set_config('search_path', 'public', false);\nCREATE TABLE after_unknown (id int);"),
        Some(SqlCreationNamespace::Unresolved)
    );
    assert_eq!(
        last_ns("SET search_path TO audit;\nEXPLAIN (ANALYZE, RANGE_TABLE) SELECT 1;\nCREATE TABLE after_benign_unknown (id int);"),
        Some(SqlCreationNamespace::Single("audit".into()))
    );
}

#[test]
fn executed_variable_uses_execute_site_namespace_and_nested_do_set_local_tracks_tx() {
    use SqlCreationNamespace::{Ambient, Single};
    let ns = |sql| -> Vec<(String, _, usize)> {
        extract_migration_facts(sql)
            .table_events
            .into_iter()
            .filter_map(|e| match e {
                SqlTableSchemaEvent::Create {
                    unqualified_table,
                    creation_namespace,
                    line,
                    ..
                } => Some((unqualified_table, creation_namespace, line)),
                _ => None,
            })
            .collect()
    };
    let var_create = "SET search_path TO audit;\nDO $$\nDECLARE cmd text := 'CREATE TABLE t (id int)';\nBEGIN\n  SET search_path TO extra;\n  EXECUTE cmd;\nEND $$;";
    assert_eq!(
        ns(var_create),
        vec![("t".into(), Single("extra".into()), 3)]
    );
    let var_set = "SET search_path TO audit;\nDO $$\nDECLARE set_cmd text := 'SET search_path TO extra';\nBEGIN NULL;\n  CREATE TABLE before_exec (id int);\n  EXECUTE set_cmd;\n  CREATE TABLE after_exec (id int);\nEND $$;";
    let set_facts = extract_migration_facts(var_set);
    assert_eq!(
        ns(var_set),
        vec![
            ("before_exec".into(), Single("audit".into()), 5),
            ("after_exec".into(), Single("extra".into()), 7)
        ]
    );
    assert_eq!(
        set_facts.search_path_before((5, 1)),
        Some(&Single("audit".into()))
    );
    let local_tx = "BEGIN;\nDO 'BEGIN SET LOCAL search_path TO audit; CREATE TABLE local_in_do (id int); END';\nCOMMIT;\nCREATE TABLE after_commit (id int);\nSET search_path TO base;\nDO 'BEGIN SET LOCAL search_path TO audit; CREATE TABLE outside_tx (id int); END';\nCREATE TABLE after_do (id int);";
    assert_eq!(
        ns(local_tx),
        vec![
            ("local_in_do".into(), Single("audit".into()), 2),
            ("after_commit".into(), Ambient, 4),
            ("outside_tx".into(), Single("audit".into()), 6),
            ("after_do".into(), Single("base".into()), 7),
        ]
    );
    assert_eq!(
        extract_migration_facts(local_tx).search_path_before((7, 1)),
        Some(&Single("base".into()))
    );

    let chained_commit = "SET search_path TO public;\nDO 'BEGIN NULL; COMMIT AND CHAIN; SET LOCAL search_path TO audit; CREATE TABLE in_do (id int); END';\nCREATE TABLE after_do (id int);";
    assert_eq!(
        ns(chained_commit),
        vec![
            ("in_do".into(), Single("audit".into()), 2),
            ("after_do".into(), Single("public".into()), 3),
        ]
    );

    let chained_rollback = "SET search_path TO public;\nDO 'BEGIN NULL; ROLLBACK AND CHAIN; SET LOCAL search_path TO audit; CREATE TABLE in_do (id int); END';\nCREATE TABLE after_do (id int);";
    assert_eq!(
        ns(chained_rollback),
        vec![
            ("in_do".into(), Single("audit".into()), 2),
            ("after_do".into(), Single("public".into()), 3),
        ]
    );
}

#[test]
fn benign_cte_where_false_and_table_defaults_keep_search_path() {
    let benign_cte = "SET search_path TO public;\nWITH marker AS (SELECT 1) SELECT set_config('search_path', 'audit', false) WHERE false;\nCREATE TABLE items (id int);";
    let benign_facts = extract_migration_facts(benign_cte);
    assert!(matches!(
        benign_facts.table_events.last(),
        Some(SqlTableSchemaEvent::Create {
            unqualified_table,
            creation_namespace: SqlCreationNamespace::Single(schema),
            ..
        }) if unqualified_table == "items" && schema == "public"
    ));
    assert!(benign_facts.schema_events.iter().all(|event| {
        !matches!(
            event.kind,
            crate::schema_state::SqlSchemaEventKind::UnknownSearchPath { .. }
        )
    }));

    let table_default = "SET search_path TO audit;\nCREATE TABLE public.settings (v text DEFAULT set_config('search_path', 'extra', false));\nCREATE TABLE t (id int);";
    assert!(matches!(
        extract_migration_facts(table_default).table_events.last(),
        Some(SqlTableSchemaEvent::Create {
            unqualified_table,
            creation_namespace: SqlCreationNamespace::Single(schema),
            ..
        }) if unqualified_table == "t" && schema == "audit"
    ));

    let ctas = "SET search_path TO audit;\nCREATE TABLE public.settings AS SELECT set_config('search_path', 'extra', false) AS v;\nCREATE TABLE t2 (id int);";
    assert!(matches!(
        extract_migration_facts(ctas).table_events.last(),
        Some(SqlTableSchemaEvent::Create {
            unqualified_table,
            creation_namespace: SqlCreationNamespace::Unresolved,
            ..
        }) if unqualified_table == "t2"
    ));
}
