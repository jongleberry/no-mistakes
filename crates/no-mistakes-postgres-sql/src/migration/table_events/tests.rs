use super::*;

fn positions(sql: &str) -> Positions {
    let mut positions = Positions::default();
    crate::migration::statements::record_new(
        &crate::migration::dynamic::Routines::new(sql),
        (false, false),
        &mut Default::default(),
        Some(&mut positions),
    );
    positions
}

fn fixture(file: &str) -> String {
    std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/table-event-forms").join(file)).unwrap()
}

#[test]
fn ordered_creates_record_explicit_temporary_namespace() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/catalog-replay-lifetimes/permanent-create.sql"
    ));
    let facts = super::super::extract_migration_facts(sql);
    let creates: Vec<_> = facts
        .table_events
        .iter()
        .filter_map(|event| match event {
            SqlTableSchemaEvent::Create {
                relation_key,
                temporary,
                ..
            } => Some((relation_key.as_str(), *temporary)),
            _ => None,
        })
        .collect();
    assert_eq!(
        creates,
        [
            ("temp_shadow", true),
            ("temp_shadow", false),
            ("pg_temp.explicit_temp", true),
        ]
    );
}

#[test]
fn ordered_events_keep_quoted_names_function_arguments_and_table_primary_keys() {
    let facts = super::super::extract_migration_facts(&fixture("schema.sql"));
    assert_eq!(facts.table_events.len(), 6, "{facts:?}");
    let SqlTableSchemaEvent::Create {
        table,
        unqualified_table,
        columns,
        ..
    } = &facts.table_events[0]
    else {
        panic!("create")
    };
    assert_eq!(table, "public.quoted.table");
    assert_eq!(unqualified_table, "quoted.table");
    assert!(columns[0].is_primary_key);
    assert_eq!(columns[2].generated_function_arg_columns, ["Input", "id"]);
    assert!(facts
        .table_events
        .windows(2)
        .all(|pair| pair[0].source_order() <= pair[1].source_order()));
}

#[test]
fn malformed_ddl_positions_are_tolerant_and_do_not_invent_names() {
    let mut positions = positions(&fixture("invalid.sql"));
    assert_eq!(positions.take("CREATE", "absent"), [usize::MAX]);
    assert_eq!(positions.take("ALTER", "foo"), [1]);
    assert_eq!(positions.take("DROP", "not an identifier"), [usize::MAX]);
}

#[test]
fn live_events_exclude_dormant_and_conditional_ddl_but_preserve_policy_facts() {
    let facts = super::super::extract_migration_facts(&fixture("execution.sql"));
    let events: Vec<_> = facts
        .table_events
        .iter()
        .map(|event| match event {
            crate::SqlTableSchemaEvent::SetSchema {
                relation_key,
                schema,
                ..
            } => {
                format!("move:{relation_key}:{schema}")
            }
            SqlTableSchemaEvent::Create { table, .. } => format!("create:{table}"),
            SqlTableSchemaEvent::AddColumn { column, .. } => format!("add:{}", column.name),
            SqlTableSchemaEvent::DropColumn { columns, .. } => {
                format!("drop_col:{}", columns.join(","))
            }
            SqlTableSchemaEvent::Drop { table, .. } => format!("drop:{table}"),
        })
        .collect();
    assert_eq!(
        events,
        [
            "create:orders",
            "create:immediate",
            "create:immediate_exec",
            "create:immediate_quoted",
            "add:actual_column"
        ]
    );
    assert!(facts
        .tables
        .iter()
        .any(|table| table.table_name == "dormant_generated"));
    assert!(facts
        .tables
        .iter()
        .any(|table| table.table_name == "conditional_created"));
    assert!(facts
        .add_columns
        .iter()
        .any(|column| column.column_name == "dormant_column"));
}

#[test]
fn transaction_projection_keeps_only_committed_table_events() {
    let facts = super::super::extract_migration_facts(&fixture("transactions.sql"));
    let events: Vec<_> = facts
        .table_events
        .iter()
        .map(|event| match event {
            crate::SqlTableSchemaEvent::SetSchema {
                relation_key,
                schema,
                ..
            } => {
                format!("move:{relation_key}:{schema}")
            }
            SqlTableSchemaEvent::Create {
                relation_key,
                temporary,
                ..
            } => format!("create:{relation_key}:temporary={temporary}"),
            SqlTableSchemaEvent::AddColumn { relation_key, .. } => {
                format!("add:{relation_key}")
            }
            SqlTableSchemaEvent::DropColumn { relation_key, .. } => {
                format!("drop_col:{relation_key}")
            }
            SqlTableSchemaEvent::Drop { relation_key, .. } => format!("drop:{relation_key}"),
        })
        .collect();
    assert_eq!(
        events,
        [
            "create:orders:temporary=false",
            "create:committed_start:temporary=false",
            "create:committed_end:temporary=false",
            "create:rollback_prepared_is_not_rollback:temporary=false",
            "create:savepoint_kept:temporary=false",
            "create:after_rollback_to:temporary=false",
            "create:after_rollback_without_keyword:temporary=false",
            "create:temporary_kept:temporary=true",
            "create:plpgsql_block_kept:temporary=false",
            "create:committed_before_chain:temporary=false",
            "create:committed_after_rollback_chain:temporary=false",
            "create:committed_before_work_chain:temporary=false",
        ]
    );
    // Projection is deliberately limited to live catalog events. Broad policy
    // facts still describe source text even when its transaction rolls back.
    assert!(facts
        .tables
        .iter()
        .any(|table| table.table_name == "rolled_back_create"));
    assert!(facts
        .add_columns
        .iter()
        .any(|column| column.column_name == "rolled_back_column"));
    assert!(facts
        .dropped_tables
        .iter()
        .any(|drop| drop.name == "orders"));
}

#[test]
fn statement_order_index_returns_earliest_exact_match() {
    let mut sql = String::new();
    for index in 0..500 {
        sql.push_str(&format!("SELECT {index}; SELECT {index};\n"));
    }
    let positions = positions(&sql);
    assert_eq!(positions.statement_order_at(1, 1, 999), vec![0]);
    assert_eq!(positions.statement_order_at(1, 11, 999), vec![1]);
    assert_eq!(positions.statement_order_at(500, 1, 999), vec![998]);
    assert_eq!(positions.statement_order_at(999, 99, 777), vec![777]);
}

#[test]
fn drop_column_records_cascade_flag() {
    let sql = "\
CREATE TABLE items (id int, a int, b int);
ALTER TABLE items DROP COLUMN a;
ALTER TABLE items DROP COLUMN b CASCADE;";
    let facts = super::super::extract_migration_facts(sql);
    let drops: Vec<_> = facts
        .table_events
        .iter()
        .filter_map(|event| match event {
            SqlTableSchemaEvent::DropColumn {
                columns, cascade, ..
            } => Some((columns.clone(), *cascade)),
            _ => None,
        })
        .collect();
    assert_eq!(
        drops,
        vec![
            (vec!["a".to_string()], false),
            (vec!["b".to_string()], true)
        ]
    );
}

#[test]
fn alter_table_emits_drop_column_before_add_column_within_one_statement() {
    let sql = "\
CREATE TABLE items (id text PRIMARY KEY, derived text);
ALTER TABLE items
  ADD COLUMN derived text GENERATED ALWAYS AS (lower(id)) STORED,
  DROP COLUMN derived;";
    let facts = super::super::extract_migration_facts(sql);
    let ops: Vec<_> = facts
        .table_events
        .iter()
        .skip(1)
        .map(|event| match event {
            crate::SqlTableSchemaEvent::SetSchema {
                relation_key,
                schema,
                ..
            } => {
                format!("move:{relation_key}:{schema}")
            }
            SqlTableSchemaEvent::DropColumn { columns, .. } => {
                format!("drop:{}", columns.join(","))
            }
            SqlTableSchemaEvent::AddColumn { column, .. } => {
                format!("add:{}:{}", column.name, column.is_generated)
            }
            _ => String::new(),
        })
        .collect();
    assert_eq!(ops, vec!["drop:derived", "add:derived:true"]);
}

#[test]
fn quoted_comma_search_path_string_resolves_single_schema_while_argument_list_stays_ordered() {
    let single_quoted_sql = "SET search_path TO 'tenant,archive'; CREATE TABLE items (id int);";
    let single_facts = super::super::extract_migration_facts(single_quoted_sql);
    let SqlTableSchemaEvent::Create {
        creation_namespace, ..
    } = &single_facts.table_events[0]
    else {
        panic!("expected Create");
    };
    assert_eq!(
        *creation_namespace,
        crate::types::SqlCreationNamespace::Single("tenant,archive".to_string())
    );

    let ordered_sql = "SET search_path TO 'tenant', 'archive'; CREATE TABLE items (id int);";
    let ordered_facts = super::super::extract_migration_facts(ordered_sql);
    let SqlTableSchemaEvent::Create {
        creation_namespace, ..
    } = &ordered_facts.table_events[0]
    else {
        panic!("expected Create");
    };
    assert_eq!(
        *creation_namespace,
        crate::types::SqlCreationNamespace::Ordered(vec![
            "tenant".to_string(),
            "archive".to_string()
        ])
    );
}

#[test]
fn discard_all_resets_creation_namespace_while_other_discard_variants_preserve_it() {
    let sql = "\
SET search_path TO tenant;
DISCARD PLANS;
CREATE TABLE kept_tenant (id int);
DISCARD ALL;
CREATE TABLE reset_ambient (id int);";
    let facts = super::super::extract_migration_facts(sql);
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
        vec![
            (
                "kept_tenant",
                crate::types::SqlCreationNamespace::Single("tenant".to_string()),
            ),
            ("reset_ambient", crate::types::SqlCreationNamespace::Ambient,),
        ]
    );
}

#[test]
fn set_schema_and_set_config_update_and_invalidate_creation_namespace() {
    let sql = "\
SET search_path TO public;
SET SCHEMA 'audit';
CREATE TABLE via_set_schema (id int);
SELECT set_config('search_path', 'reporting', false);
CREATE TABLE via_set_config (id int);
BEGIN;
SELECT set_config('search_path', 'tx_only', true);
CREATE TABLE via_local_config (id int);
COMMIT;
CREATE TABLE after_commit (id int);
WITH s AS (SELECT set_config('search_path', 'dynamic', false)) SELECT 1 FROM s;
CREATE TABLE after_cte_config (id int);
SET LOCAL SCHEMA 'ignored_outside_tx';
CREATE TABLE after_local_outside_tx (id int);";
    let facts = super::super::extract_migration_facts(sql);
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
        vec![
            (
                "via_set_schema",
                crate::types::SqlCreationNamespace::Single("audit".to_string()),
            ),
            (
                "via_set_config",
                crate::types::SqlCreationNamespace::Single("reporting".to_string()),
            ),
            (
                "via_local_config",
                crate::types::SqlCreationNamespace::Single("tx_only".to_string()),
            ),
            (
                "after_commit",
                crate::types::SqlCreationNamespace::Single("reporting".to_string()),
            ),
            (
                "after_cte_config",
                crate::types::SqlCreationNamespace::Unresolved,
            ),
            (
                "after_local_outside_tx",
                crate::types::SqlCreationNamespace::Unresolved,
            ),
        ]
    );
}

#[test]
fn immediate_do_and_static_execute_inherit_enclosing_search_path() {
    let sql = "\
SET search_path TO audit;
DO $$ BEGIN EXECUTE 'CREATE TABLE exec_in_do (id int)'; END $$;
DO 'BEGIN CREATE TABLE quoted_do_tbl (id int); SET search_path TO extra; EXECUTE ''CREATE TABLE nested_exec (id int)''; END';
CREATE TABLE after_quoted_do (id int);";
    let facts = super::super::extract_migration_facts(sql);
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
    assert!(
        namespaces.contains(&(
            "exec_in_do",
            crate::types::SqlCreationNamespace::Single("audit".to_string())
        )),
        "{namespaces:?}"
    );
    assert!(
        namespaces.contains(&(
            "quoted_do_tbl",
            crate::types::SqlCreationNamespace::Single("audit".to_string())
        )),
        "{namespaces:?}"
    );
    assert!(
        namespaces.contains(&(
            "nested_exec",
            crate::types::SqlCreationNamespace::Single("extra".to_string())
        )),
        "{namespaces:?}"
    );
    assert!(
        namespaces.contains(&(
            "after_quoted_do",
            crate::types::SqlCreationNamespace::Single("extra".to_string())
        )),
        "{namespaces:?}"
    );
    assert_eq!(
        facts.search_path_before((4, 1)),
        Some(&crate::types::SqlCreationNamespace::Single(
            "extra".to_string()
        )),
        "{namespaces:?}"
    );
}

#[test]
fn dynamic_rolled_back_events_and_nested_set_config_coverage() {
    use crate::extract_migration_facts;
    let dynamic_sql = "DO $$\nBEGIN\n  SET search_path TO app;\n  BEGIN\n    CREATE TABLE t (id int);\n    ROLLBACK;\n  END;\nEND $$;\nDO $$\nBEGIN\n  EXECUTE 'BEGIN; CREATE TABLE e (id int); ROLLBACK;';\nEND $$;\n";
    let dynamic_facts = extract_migration_facts(dynamic_sql);
    assert!(!dynamic_facts.rolled_back_table_events.is_empty());

    let nested_sql = "\
SELECT 1 WHERE set_config('search_path', current_user, true) IS NOT NULL;\n\
SELECT 1 WHERE set_config(setting_name => 'search_path', new_value => 'app', is_local => false) IS NOT NULL;\n\
SELECT 1 WHERE set_config(1, 'app', false) IS NOT NULL;\n\
SELECT 1 WHERE set_config(current_user, 'app', false) IS NOT NULL;\n\
SELECT set_config('search_path', 'app', true::pg_catalog.bool);\n\
SELECT set_config('search_path', 'app', true::pg_catalog.boolean);\n\
SELECT set_config('search_path', 'app', true::integer);\n";
    let nested_facts = extract_migration_facts(nested_sql);
    assert!(!nested_facts.search_path_changes.is_empty());

    let discard_sql = "CREATE TEMP TABLE t (id int);\nDISCARD TEMP;\n";
    let discard_facts = extract_migration_facts(discard_sql);
    let state = crate::schema_state::SchemaState::from_named_files(&[("01.sql", &discard_facts)]);
    assert!(state.relation("pg_temp", "t").is_none());
}

#[test]
fn foreign_table_rename_in_do_preserves_later_regular_alter_table_position() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-state/edge-cases/do_foreign_rename_then_regular_generated.sql"
    ));
    let facts = crate::extract_migration_facts(sql);
    let add_line = facts
        .table_events
        .iter()
        .find_map(|event| match event {
            SqlTableSchemaEvent::AddColumn {
                line,
                relation_key,
                column,
                ..
            } if relation_key == "public.events" && column.name == "score" => Some(*line),
            _ => None,
        })
        .expect("regular ALTER TABLE ADD COLUMN score event should exist");
    assert_eq!(add_line, 13, "{:#?}", facts.table_events);
}
