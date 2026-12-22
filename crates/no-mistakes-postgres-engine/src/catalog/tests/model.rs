use super::super::{
    CatalogCheck, CatalogColumn, CatalogForeignKey, CatalogUnique, GeneratedKind, RelationKind,
    ResolvedArbiter, TriggerEvent, TriggerTiming,
};
use super::load_fixture;

#[test]
fn full_snapshot_fills_the_read_only_model() {
    let catalog = load_fixture("full.json").unwrap();
    assert_eq!(
        catalog
            .tables()
            .map(|table| table.name.as_str())
            .collect::<Vec<_>>(),
        ["accounts", "events"]
    );
    assert!(catalog.table("missing").is_none());

    let accounts = catalog.table("accounts").unwrap();
    assert_eq!(accounts.relation_kind, RelationKind::Table);
    assert_eq!(accounts.comment.as_deref(), Some("customer accounts"));
    assert_eq!(
        accounts.primary_key.as_deref(),
        Some(["id".to_string()].as_slice())
    );
    assert_eq!(
        accounts.columns,
        vec![
            CatalogColumn {
                name: "id".to_string(),
                data_type: "uuid".to_string(),
                authored_array_type: None,
                type_uncertainty: None,
                nullable: false,
                default_expression: None,
                generated: None,
                generated_expression: None,
                identity: None,
                comment: Some("primary key".to_string()),
                ordinal_position: 1,
            },
            CatalogColumn {
                name: "display_name".to_string(),
                data_type: "text".to_string(),
                authored_array_type: None,
                type_uncertainty: None,
                nullable: true,
                default_expression: None,
                generated: None,
                generated_expression: None,
                identity: None,
                comment: None,
                ordinal_position: 2,
            },
            CatalogColumn {
                name: "is_active".to_string(),
                data_type: "boolean".to_string(),
                authored_array_type: None,
                type_uncertainty: None,
                nullable: false,
                default_expression: Some("true".to_string()),
                generated: None,
                generated_expression: None,
                identity: None,
                comment: None,
                ordinal_position: 3,
            },
            CatalogColumn {
                name: "created_at".to_string(),
                data_type: "timestamp with time zone".to_string(),
                authored_array_type: None,
                type_uncertainty: None,
                nullable: false,
                default_expression: None,
                generated: Some(GeneratedKind::Virtual),
                generated_expression: Some("uuid_extract_timestamp(id)".to_string()),
                identity: None,
                comment: None,
                ordinal_position: 4,
            },
        ]
    );
    assert_eq!(
        accounts.foreign_keys,
        vec![CatalogForeignKey {
            name: "accounts_owner_fk".to_string(),
            columns: vec!["owner_id".to_string()],
            referenced_table: "users".to_string(),
            referenced_columns: vec!["id".to_string()],
            on_delete: "set null".to_string(),
            on_update: "no action".to_string(),
            validated: false,
            deferrable: true,
        }]
    );
    assert_eq!(
        accounts.check_constraints,
        vec![CatalogCheck {
            name: "accounts_active_check".to_string(),
            definition: "CHECK ((is_active = true))".to_string(),
            validated: true,
        }]
    );
    assert_eq!(
        accounts.unique_constraints,
        vec![CatalogUnique {
            name: "accounts_display_name_key".to_string(),
            columns: vec!["display_name".to_string()],
            definition: None,
        }]
    );
    super::order::assert_account_indexes(accounts);
    let trigger = &accounts.triggers[0];
    assert_eq!(trigger.name, "trigger_accounts_touch");
    assert_eq!(trigger.timing, TriggerTiming::Before);
    assert_eq!(trigger.events, vec![TriggerEvent::Update]);
    assert_eq!(trigger.update_columns, vec!["display_name".to_string()]);
    assert!(trigger.for_each_row);
    assert_eq!(trigger.function, "fn_touch");
    assert_eq!(trigger.arguments, vec!["updated_at".to_string()]);
    assert_eq!(trigger.when, None);
    assert!(trigger.matches(
        "fn_touch",
        TriggerTiming::Before,
        &[TriggerEvent::Update],
        true
    ));
    assert!(trigger.matches("fn_touch", TriggerTiming::Before, &[], true));
    assert!(!trigger.matches(
        "fn_touch",
        TriggerTiming::Before,
        &[TriggerEvent::Insert],
        true
    ));
    assert!(!trigger.matches(
        "fn_other",
        TriggerTiming::Before,
        &[TriggerEvent::Update],
        true
    ));
    assert!(!trigger.matches(
        "fn_touch",
        TriggerTiming::After,
        &[TriggerEvent::Update],
        true
    ));
    assert!(!trigger.matches(
        "fn_touch",
        TriggerTiming::Before,
        &[TriggerEvent::Update],
        false
    ));
    assert!(matches!(
        catalog.resolve_columns("accounts", &["id".to_string()], None),
        ResolvedArbiter::Exact(_)
    ));
    assert_eq!(
        catalog.resolve_columns("accounts", &["display_name".to_string()], None),
        ResolvedArbiter::Unresolved
    );

    super::declared_returns::assert_related_objects(&catalog);
}

#[test]
fn complete_catalog_loads_unique_definitions_and_policy_details() {
    use crate::{CatalogPolicyDetails, PolicyCommand};
    use std::collections::BTreeMap;

    let catalog = load_fixture("unique-and-policy-details.json").unwrap();
    let accounts = catalog.table("accounts").unwrap();
    assert_eq!(
        accounts.unique_constraints,
        vec![
            CatalogUnique {
                name: "accounts_code_key".to_string(),
                columns: vec!["code".to_string()],
                definition: Some("UNIQUE (code) DEFERRABLE INITIALLY DEFERRED".to_string()),
            },
            CatalogUnique {
                name: "accounts_email_key".to_string(),
                columns: vec!["email".to_string()],
                definition: Some("UNIQUE (email)".to_string()),
            },
        ]
    );

    let rls = catalog.relation_row_security("accounts").unwrap();
    assert!(rls.enabled && rls.forced);
    assert_eq!(rls.policies["\"Mixed.Policy\""], PolicyCommand::Update);
    assert_eq!(rls.policies["omitted_predicates"], PolicyCommand::All);
    assert_eq!(rls.policies["public_select"], PolicyCommand::Select);
    let details = rls.policy_details.as_ref().unwrap();
    assert_eq!(
        details["\"Mixed.Policy\""],
        CatalogPolicyDetails {
            roles: vec!["AppWriter".to_string(), "app_reader".to_string()],
            using: Some("(id > 0)".to_string()),
            with_check: Some("(id > 10)".to_string()),
        }
    );
    assert_eq!(
        details["omitted_predicates"],
        CatalogPolicyDetails {
            roles: vec!["app_reader".to_string()],
            using: None,
            with_check: None,
        }
    );
    assert_eq!(
        details["public_select"],
        CatalogPolicyDetails {
            roles: vec!["public".to_string()],
            using: Some("(id > 0)".to_string()),
            with_check: None,
        }
    );

    let plain = catalog.relation_row_security("plain_items").unwrap();
    assert!(!plain.enabled && !plain.forced);
    assert!(plain.policies.is_empty());
    assert_eq!(plain.policy_details, Some(BTreeMap::new()));
}

#[test]
fn legacy_catalog_without_unique_definition_or_policy_details_leaves_them_unknown() {
    use crate::PolicyCommand;

    let catalog = load_fixture("unique-and-policy-details-legacy.json").unwrap();
    let accounts = catalog.table("accounts").unwrap();
    assert_eq!(
        accounts.unique_constraints,
        vec![CatalogUnique {
            name: "accounts_email_key".to_string(),
            columns: vec!["email".to_string()],
            definition: None,
        }]
    );
    let rls = catalog.relation_row_security("accounts").unwrap();
    assert!(rls.enabled && !rls.forced);
    assert_eq!(rls.policies["public_select"], PolicyCommand::Select);
    assert!(
        rls.policy_details.is_none(),
        "missing policyDetails must load as None (unknown), never Some(empty)"
    );
}
