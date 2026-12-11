use super::{reconcile, SnapshotColumn};
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};

#[test]
fn reconciliation_requires_a_compatible_qualified_owner() {
    let sql = include_str!(
        "../../../../../../../test-cases/rules/postgres-array-columns/fixture/search-path-type-shadow/01_accounts.sql"
    );
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01_accounts.sql", &facts)]);
    let column = &state.relation("public", "accounts").unwrap().columns[0];
    for (observed_type, compatible, resolved) in [
        ("audit.account_state[]", true, true),
        ("public.account_state[]", true, true),
        ("account_state[]", true, false),
        ("audit.account_state", false, false),
        ("archive.account_state[]", false, false),
        ("audit.other_state[]", false, false),
    ] {
        let mut replayed = SnapshotColumn {
            data_type: column.data_type.clone(),
            uncertain_type_owner: true,
            ..Default::default()
        };
        let observed = SnapshotColumn {
            data_type: observed_type.into(),
            ..Default::default()
        };
        assert_eq!(reconcile(column, &mut replayed, &observed), compatible);
        assert_eq!(replayed.uncertain_type_owner, !resolved);
        assert_eq!(
            replayed.data_type,
            if resolved {
                observed_type
            } else {
                "account_state[]"
            }
        );
    }
}
