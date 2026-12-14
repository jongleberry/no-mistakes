use super::super::extract_migration_facts;
use super::*;
use crate::types::SqlCreationNamespace;

#[test]
fn on_commit_drop_lifecycle() {
    let summary = |sql| -> Vec<(&'static str, String, usize)> {
        extract_migration_facts(sql)
            .table_events
            .into_iter()
            .map(|e| match e {
                SqlTableSchemaEvent::SetSchema {
                    relation_key, line, ..
                } => ("move", relation_key, line),
                SqlTableSchemaEvent::Create {
                    relation_key, line, ..
                } => ("create", relation_key, line),
                SqlTableSchemaEvent::Drop {
                    relation_key, line, ..
                } => ("drop", relation_key, line),
                SqlTableSchemaEvent::AddColumn {
                    relation_key, line, ..
                } => ("add", relation_key, line),
                SqlTableSchemaEvent::DropColumn {
                    relation_key, line, ..
                } => ("drop_col", relation_key, line),
            })
            .collect()
    };

    assert_eq!(
        summary("BEGIN;\nCREATE TEMP TABLE items (id int) ON COMMIT DROP;\nCOMMIT;"),
        vec![
            ("create", "items".into(), 2),
            ("drop", "pg_temp.items".into(), 3),
        ]
    );
    assert_eq!(
        summary(
            "BEGIN;\nSAVEPOINT sp;\nCREATE TEMP TABLE items (id int) ON COMMIT DROP;\nROLLBACK TO sp;\nCOMMIT;"
        ),
        vec![]
    );
    assert_eq!(
        summary("CREATE TEMP TABLE items (id int) ON COMMIT DROP;"),
        vec![]
    );
    assert_eq!(
        summary(
            "CREATE TEMP TABLE items (id int);\nBEGIN;\nCREATE TEMP TABLE IF NOT EXISTS items (id int) ON COMMIT DROP;\nCOMMIT;"
        ),
        vec![
            ("create", "items".into(), 1),
            ("create", "items".into(), 3),
        ]
    );
    assert_eq!(
        summary(
            "DO $$ BEGIN NULL;\nCREATE TEMP TABLE items (id int) ON COMMIT DROP;\nEND; $$;\nCREATE TABLE after_do (id int);"
        ),
        vec![
            ("create", "items".into(), 2),
            ("drop", "pg_temp.items".into(), 3),
            ("create", "after_do".into(), 4),
        ]
    );
    assert_eq!(
        summary(
            "BEGIN;\nCREATE TEMP TABLE items (id int) ON COMMIT DROP;\nDROP TABLE items;\nCREATE TEMP TABLE items (id int);\nCOMMIT;"
        ),
        vec![
            ("create", "items".into(), 2),
            ("drop", "items".into(), 3),
            ("create", "items".into(), 4),
        ]
    );
    assert_eq!(
        summary(
            "BEGIN;\nCREATE TEMP TABLE a (id int) ON COMMIT DROP;\nCOMMIT AND CHAIN;\nCREATE TEMP TABLE b (id int) ON COMMIT DROP;\nCOMMIT;"
        ),
        vec![
            ("create", "a".into(), 2),
            ("drop", "pg_temp.a".into(), 3),
            ("create", "b".into(), 4),
            ("drop", "pg_temp.b".into(), 5),
        ]
    );
    assert_eq!(
        summary(
            "BEGIN;\nCREATE TEMP TABLE a (id int) ON COMMIT DROP;\nROLLBACK AND CHAIN;\nCREATE TEMP TABLE b (id int) ON COMMIT DROP;\nROLLBACK;"
        ),
        vec![]
    );
    assert_eq!(
        summary(
            "BEGIN;\nSAVEPOINT sp;\nCREATE TEMP TABLE a (id int) ON COMMIT DROP;\nRELEASE SAVEPOINT sp;\nCOMMIT;"
        ),
        vec![
            ("create", "a".into(), 3),
            ("drop", "pg_temp.a".into(), 5),
        ]
    );
    assert_eq!(
        summary(
            "DO $$ BEGIN NULL;\nCREATE TEMP TABLE a (id int) ON COMMIT DROP;\nDROP TABLE a;\nEND; $$;"
        ),
        vec![
            ("create", "a".into(), 2),
            ("drop", "a".into(), 3),
        ]
    );
}

#[test]
fn multi_set_config_marks_subsequent_table_namespace_unresolved() {
    let sql = "\
SET search_path TO audit;
SELECT set_config('search_path', 'a', false), set_config('search_path', 'b', true);
CREATE TABLE after_multi (id int);";
    let facts = extract_migration_facts(sql);
    assert!(matches!(
        facts.table_events.last(),
        Some(SqlTableSchemaEvent::Create {
            unqualified_table,
            creation_namespace: SqlCreationNamespace::Unresolved,
            ..
        }) if unqualified_table == "after_multi"
    ));

    let cast_local = "\
SET search_path TO public;
SELECT set_config('search_path', 'audit', TRUE::boolean);
CREATE TABLE after_cast_local (id int);";
    let cast_facts = extract_migration_facts(cast_local);
    assert!(matches!(
        cast_facts.table_events.last(),
        Some(SqlTableSchemaEvent::Create {
            unqualified_table,
            creation_namespace: SqlCreationNamespace::Single(schema),
            ..
        }) if unqualified_table == "after_cast_local" && schema == "public"
    ));

    let nested_and_subquery = "\
SET search_path TO audit;
SELECT set_config('search_path', 'extra', true), length(set_config('search_path', 'third', false));
CREATE TABLE after_nested (id int);";
    assert!(matches!(
        extract_migration_facts(nested_and_subquery).table_events.last(),
        Some(SqlTableSchemaEvent::Create {
            unqualified_table,
            creation_namespace: SqlCreationNamespace::Unresolved,
            ..
        }) if unqualified_table == "after_nested"
    ));

    let sibling_subquery = "\
SET search_path TO public;
SELECT set_config('search_path', 'public', TRUE::boolean), (SELECT set_config('search_path', 'audit', false));
CREATE TABLE after_subquery (id int);";
    assert!(matches!(
        extract_migration_facts(sibling_subquery).table_events.last(),
        Some(SqlTableSchemaEvent::Create {
            unqualified_table,
            creation_namespace: SqlCreationNamespace::Unresolved,
            ..
        }) if unqualified_table == "after_subquery"
    ));

    let cte_where_false = "\
SET search_path TO public;
WITH changed AS (INSERT INTO public.log VALUES (set_config('search_path', 'extra', false)) RETURNING v)
SELECT 1 WHERE false;
CREATE TABLE after_cte (id int);";
    assert!(matches!(
        extract_migration_facts(cte_where_false).table_events.last(),
        Some(SqlTableSchemaEvent::Create {
            unqualified_table,
            creation_namespace: SqlCreationNamespace::Unresolved,
            ..
        }) if unqualified_table == "after_cte"
    ));
}
