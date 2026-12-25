use super::check_json_snapshot;

#[test]
fn postgres_spread_options_check_json_snapshot() {
    // `clean.ts` must stay quiet. Each function in `locks.ts`, `replaced.ts` and
    // `forwarded.ts` lists the lock of the helper it calls. Each function in
    // `gaps.ts` and `derived.ts` keeps a gap.
    let root =
        check_json_snapshot::rules_path("postgres-lock-inventory", "fixture", "spread-options");
    let config = |name: &str| (root.clone(), root.join(name));
    let (inventory, option_properties) =
        (config(".no-mistakes.yml"), config("option-properties.yml"));
    let (reason, written_rows) = (config("lock-reason.yml"), config("lock-written-rows.yml"));
    check_json_snapshot::assert_saved_fixture(
        "postgres_spread_options",
        &[
            ("lock_inventory", inventory.0, inventory.1),
            (
                "lock_inventory_option_properties",
                option_properties.0,
                option_properties.1,
            ),
            ("lock_reason", reason.0, reason.1),
            ("lock_written_rows", written_rows.0, written_rows.1),
        ],
    );
}
