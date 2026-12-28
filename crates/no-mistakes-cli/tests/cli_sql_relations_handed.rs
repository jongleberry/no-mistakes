use super::{rows, run_executors};

#[test]
fn handed_builders_cli() {
    let handed = run_executors(&[
        "src/handed-builder.ts",
        "--sql-tag",
        "@example/db#sql",
        "--import-specifier",
        "@example/db",
    ]);
    assert_eq!(
        rows(&handed, "relations", &["line", "relation", "access"]),
        [
            "5 handed_items read",
            "7 handed_items read",
            "9 aliased_orders read",
            "12 aliased_orders read",
            "14 local_accounts read",
            "18 reused_events read",
            "22 after_shipments read",
            "23 after_shipments read",
            "30 handed_interpolated_orders read",
            "34 handed_where_invoices read",
            "38 handed_wrapped_tickets read",
            "39 handed_wrapped_tickets read",
            "42 plain_bind_customers read",
            "46 local_interpolated_projects read",
        ]
    );
    assert_eq!(
        rows(&handed, "unresolved", &["line", "reason"]),
        [
            "7 unread-argument",
            "12 unread-argument",
            "30 unread-argument",
            "34 unread-argument",
            "39 unread-argument",
        ],
        "{handed:#?}"
    );
}

#[test]
fn mixed_builder_handoff() {
    let report = run_executors(&[
        "src/mixed-builder.ts",
        "--sql-tag",
        "@example/db#sql",
        "--import-specifier",
        "@example/db",
    ]);
    assert_eq!(
        rows(&report, "unresolved", &["line", "reason"]),
        [
            "7 unread-argument",
            "7 unread-interpolation",
            "11 unread-argument"
        ]
    );
}
