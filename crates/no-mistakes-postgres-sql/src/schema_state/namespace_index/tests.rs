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
