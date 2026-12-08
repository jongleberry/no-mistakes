use super::*;
use crate::extract_migration_facts;
use crate::schema_state::{SqlSchemaEventKind, SqlSchemaTableMutation};

#[test]
fn round9_aggregate_set_config_do_rollback_and_renamed_temp_commit() {
    let agg_sql = "\
SET search_path TO public;\n\
WITH marker AS (SELECT 1)\n\
SELECT count(*), set_config('search_path', 'audit', false) WHERE false;\n\
CREATE TABLE items (id int);\n";
    let agg_facts = extract_migration_facts(agg_sql);
    assert!(matches!(
        agg_facts.table_events.last(),
        Some(SqlTableSchemaEvent::Create {
            creation_namespace: crate::types::SqlCreationNamespace::Unresolved,
            ..
        })
    ));

    let rb_rename_sql = "\
CREATE TABLE public.items (id int);\n\
DO $$ BEGIN NULL; ALTER TABLE public.items RENAME TO discarded; ROLLBACK; END $$;\n";
    let rb_rename_facts = extract_migration_facts(rb_rename_sql);
    assert!(
        !rb_rename_facts.schema_events.iter().any(|ev| matches!(
            &ev.kind,
            SqlSchemaEventKind::AlterTable {
                mutation: SqlSchemaTableMutation::RenameTable { .. },
                ..
            }
        )),
        "{:?}",
        rb_rename_facts.schema_events
    );

    let rename_tx_sql = "\
BEGIN;\n\
CREATE TEMP TABLE old_items (id int) ON COMMIT DROP;\n\
ALTER TABLE pg_temp.old_items RENAME TO new_items;\n\
COMMIT;\n";
    let rename_tx_facts = extract_migration_facts(rename_tx_sql);
    assert!(
        rename_tx_facts.table_events.iter().any(|ev| matches!(
            ev,
            SqlTableSchemaEvent::Drop {
                on_commit_only: true,
                relation_key,
                ..
            } if relation_key == "pg_temp.new_items"
        )),
        "{:?}",
        rename_tx_facts.table_events
    );

    let rename_do_sql = "\
DO $$ BEGIN NULL;\n\
CREATE TEMP TABLE old_items (id int) ON COMMIT DROP;\n\
ALTER TABLE old_items RENAME TO new_items;\n\
COMMIT; END $$;\n";
    let rename_do_facts = extract_migration_facts(rename_do_sql);
    assert!(
        rename_do_facts.table_events.iter().any(|ev| matches!(
            ev,
            SqlTableSchemaEvent::Drop {
                on_commit_only: true,
                relation_key,
                ..
            } if relation_key == "pg_temp.new_items"
        )),
        "{:?}",
        rename_do_facts.table_events
    );

    let rb_write_sql = "DO $$ BEGIN NULL; CREATE TEMP TABLE x (id int); ROLLBACK; END $$;\n";
    let rb_write_facts = extract_migration_facts(rb_write_sql);
    assert!(rb_write_facts.table_events.is_empty());
    assert!(
        rb_write_facts
            .rolled_back_table_events
            .iter()
            .any(|(ev, pos)| matches!(
                ev,
                SqlTableSchemaEvent::Create { relation_key, .. } if relation_key == "x"
            ) && *pos > (1, 1)),
        "{:?}",
        rb_write_facts.rolled_back_table_events
    );
}

#[test]
fn nested_do_scopes_and_path_temporariness_recompute() {
    let summary = |sql| -> Vec<(String, crate::types::SqlCreationNamespace, bool)> {
        extract_migration_facts(sql)
            .table_events
            .into_iter()
            .filter_map(|e| match e {
                SqlTableSchemaEvent::Create {
                    unqualified_table,
                    creation_namespace,
                    temporary,
                    ..
                } => Some((unqualified_table, creation_namespace, temporary)),
                _ => None,
            })
            .collect()
    };
    let single = |s: &str| crate::types::SqlCreationNamespace::Single(s.into());

    assert_eq!(
        summary(
            "SET search_path TO public;\nDO 'BEGIN NULL; DO ''BEGIN SET LOCAL search_path TO audit; END''; CREATE TABLE t (id int); END';\nCREATE TABLE after_do (id int);"
        ),
        vec![
            ("t".into(), single("audit"), false),
            ("after_do".into(), single("public"), false),
        ]
    );

    assert_eq!(
        summary(
            "SET search_path TO public;\nDO 'BEGIN NULL; COMMIT; SET LOCAL search_path TO audit; CREATE TABLE t (id int); END';\nCREATE TABLE after_do (id int);"
        ),
        vec![
            ("t".into(), single("audit"), false),
            ("after_do".into(), single("public"), false),
        ]
    );

    assert_eq!(
        summary(
            "SET search_path TO pg_temp;\nBEGIN;\nDO 'BEGIN SET LOCAL search_path TO public; CREATE TABLE t (id int); END';\nCOMMIT;"
        ),
        vec![("t".into(), single("public"), false)]
    );
}

#[test]
fn do_execute_and_internal_transactions_keep_incarnation_lifetimes() {
    let events = extract_migration_facts(
        "DO $$ BEGIN\n  EXECUTE 'CREATE TEMP TABLE items (id int) ON COMMIT DROP';\n  DROP TABLE items;\nEND $$;",
    )
    .table_events;
    assert_eq!(events.len(), 2, "{events:?}");
    assert!(matches!(
        &events[0],
        SqlTableSchemaEvent::Create {
            temporary: true,
            on_commit_drop: true,
            relation_key,
            ..
        } if relation_key == "items"
    ));
    assert!(matches!(
        &events[1],
        SqlTableSchemaEvent::Drop {
            relation_key,
            on_commit_only: false,
            ..
        } if relation_key == "items"
    ));

    let do_commit = extract_migration_facts(
        "DO $$ BEGIN NULL;\n  CREATE TEMP TABLE t (id int) ON COMMIT DROP;\n  COMMIT;\n  CREATE TEMP TABLE IF NOT EXISTS t (id int);\nEND $$;",
    )
    .table_events;
    assert_eq!(do_commit.len(), 3, "{do_commit:?}");
    assert!(matches!(
        &do_commit[1],
        SqlTableSchemaEvent::Drop {
            relation_key,
            line: 3,
            on_commit_only: true,
            ..
        } if relation_key == "pg_temp.t"
    ));

    let do_rollback = extract_migration_facts(
        "DO $$ BEGIN NULL;\n  CREATE TEMP TABLE rolled_back (id int);\n  ROLLBACK;\n  CREATE TEMP TABLE kept (id int);\nEND $$;",
    )
    .table_events;
    assert_eq!(do_rollback.len(), 1, "{do_rollback:?}");
    assert!(matches!(
        &do_rollback[0],
        SqlTableSchemaEvent::Create { relation_key, .. } if relation_key == "kept"
    ));
}
