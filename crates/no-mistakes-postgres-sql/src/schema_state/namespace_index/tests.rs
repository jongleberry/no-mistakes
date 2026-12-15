use super::SchemaNamespaceIndex;
use crate::migration::extract_migration_facts;
use crate::schema_state::SchemaState;

fn assert_namespace_index_consistent(state: &SchemaState) {
    let rebuilt = SchemaNamespaceIndex::from_relations(&state.relations);
    assert_eq!(
        state.namespace_index, rebuilt,
        "namespace_index diverged from SchemaState::relations"
    );
}

#[test]
fn namespace_index_avoids_linear_scans_and_restores_savepoint_and_tx_rollbacks() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-state/edge-cases/namespace_index_work_and_rollback.sql"
    ));
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("001_work_and_rollback.sql", &facts)]);
    assert_namespace_index_consistent(&state);

    assert!(state.schema_has_index_name("public", "item_46_code_lookup_idx"));
    assert!(!state.schema_has_index_name("public", "item_46_code_idx"));
    assert!(!state.schema_has_index_name("public", "item_47_code_idx"));
    assert!(state.relation("public", "item_48").is_none());
    assert!(state.relation("public", "tx_rb").is_none());
    assert!(state.relation("public", "tx_opt").is_none());
    assert!(state.relation("public", "sp_rb").is_none());
    assert!(state.relation("public", "sp_opt").is_none());

    assert!(state.schema_has_index_name("public", "item_49_code_idx"));
    assert!(
        !state.schema_has_uncertain_index_coverage("public"),
        "unexpected uncertain index coverage in public: {:?}",
        state.namespace_index
    );
    assert!(!state.schema_has_uncertain_index_names("public"));
    assert!(
        !state.relation("public", "item_49").unwrap().indexes["item_49_code_idx"].name_uncertain
    );
    assert!(
        state.relation("staging", "staged_items").unwrap().indexes["staged_items_code_idx"]
            .name_uncertain
    );

    assert!(state.schema_has_index_name("archive", "item_view_idx"));
    assert!(!state.schema_has_index_name("public", "item_view_idx"));
    assert!(state.schema_has_index_name("public", "item_45_code_idx"));
}

#[test]
fn namespace_index_restores_across_live_transaction_rollback() {
    let f1 = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-state/edge-cases/namespace_index_tx_rollback_01.sql"
    )));
    let f2 = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-state/edge-cases/namespace_index_tx_rollback_02.sql"
    )));
    let state = SchemaState::from_named_files(&[("001.sql", &f1), ("002.sql", &f2)]);
    assert_namespace_index_consistent(&state);

    assert!(state.schema_has_index_name("public", "accounts_code_idx"));
    assert!(state.schema_has_index_name("public", "orders_code_idx"));
    assert!(!state.schema_has_index_name("public", "accounts_shadow_code_idx"));
    assert!(!state.schema_has_index_name("public", "tx_uncertain_code_idx"));
    assert!(!state.schema_has_uncertain_index_names("public"));
    assert!(
        !state.schema_has_uncertain_index_coverage("public"),
        "unexpected uncertain index coverage in public: {:?}",
        state.namespace_index
    );
    assert!(
        !state.relation("public", "after_tx").unwrap().indexes["after_tx_code_idx"].name_uncertain
    );
    assert!(
        state.relation("staging", "after_stage").unwrap().indexes["after_stage_code_idx"]
            .name_uncertain
    );
}

#[test]
fn drop_column_and_foreign_partition_sync_namespace_immediately() {
    let drop_sql = "
        CREATE TABLE public.items (id bigint, legacy text);
        CREATE INDEX items_legacy_idx ON public.items (legacy);
        ALTER TABLE public.items DROP COLUMN legacy;
        DROP INDEX IF EXISTS public.items_legacy_idx;
    ";
    let drop_facts = extract_migration_facts(drop_sql);
    let drop_state = SchemaState::from_named_files(&[("001_drop.sql", &drop_facts)]);
    assert_namespace_index_consistent(&drop_state);
    assert!(!drop_state.schema_has_index_name("public", "items_legacy_idx"));

    let attach_sql = "
        CREATE TABLE public.events (id bigint, tenant_id bigint) PARTITION BY LIST (tenant_id);
        CREATE FOREIGN TABLE public.events_ext (id bigint, tenant_id bigint) SERVER ext_srv;
        ALTER TABLE public.events ATTACH PARTITION public.events_ext FOR VALUES IN (1);
        ALTER TABLE public.events RENAME TO events_v2;
        CREATE INDEX events_v2_idx ON ONLY public.events_v2 (id);
    ";
    let attach_facts = extract_migration_facts(attach_sql);
    let attach_state = SchemaState::from_named_files(&[("002_attach.sql", &attach_facts)]);
    assert_namespace_index_consistent(&attach_state);
    assert!(attach_state.has_partition_children(&("public".into(), "events_v2".into())));
    assert!(
        attach_state
            .relation("public", "events_v2")
            .unwrap()
            .indexes["events_v2_idx"]
            .needs_explicit_validation
    );
}

#[test]
fn replay_regression_partition_copies() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-state/edge-cases/namespace_partition_copies.sql"
    ));
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("copies.sql", &facts)]);
    assert_namespace_index_consistent(&state);
    let mut report = String::new();
    for ((schema, name), relation) in &state.relations {
        let indexes = relation
            .indexes
            .keys()
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        report.push_str(&format!("{schema}.{name} [{indexes}]\n"));
    }
    insta::assert_snapshot!("partition_copies", report);
}

#[test]
fn server_cascade_replacement_can_shadow_a_guarded_index_in_the_next_file() {
    let first = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-state/edge-cases/namespace_server_01.sql"
    )));
    let second = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-state/edge-cases/namespace_server_02.sql"
    )));
    let state = SchemaState::from_named_files(&[("01.sql", &first), ("02.sql", &second)]);
    assert!(!state.relation("public", "reports").unwrap().indexes["report_idx"].proven);
    assert_namespace_index_consistent(&state);
}
