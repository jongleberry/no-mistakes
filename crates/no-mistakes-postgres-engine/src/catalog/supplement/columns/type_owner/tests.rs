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
    for (observed_type, scopes, compatible, resolved) in [
        (
            "audit.account_state[]",
            (None, None),
            true,
            Some("audit.account_state[]"),
        ),
        (
            "public.account_state[]",
            (None, None),
            true,
            Some("public.account_state[]"),
        ),
        ("account_state[]", (None, None), true, None),
        (
            "account_state[]",
            (Some("audit"), Some("audit")),
            true,
            Some("account_state[]"),
        ),
        (
            "account_state[]",
            (Some("audit"), None),
            true,
            Some("audit.account_state[]"),
        ),
        ("audit.account_state", (None, None), false, None),
        ("archive.account_state[]", (None, None), false, None),
        ("audit.other_state[]", (None, None), false, None),
    ] {
        let mut replayed = SnapshotColumn {
            data_type: column.data_type.clone(),
            possible_type_schemas: column.possible_type_schemas.clone(),
            ..Default::default()
        };
        let observed = SnapshotColumn {
            data_type: observed_type.into(),
            ..Default::default()
        };
        assert_eq!(
            reconcile(column, &mut replayed, &observed, scopes),
            compatible
        );
        assert_eq!(replayed.uncertain_type_owner(), resolved.is_none());
        assert_eq!(replayed.data_type, resolved.unwrap_or("account_state[]"));
    }
}
