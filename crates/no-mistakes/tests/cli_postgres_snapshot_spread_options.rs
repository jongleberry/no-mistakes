use super::check_json_snapshot;

#[test]
fn postgres_spread_options_check_json_snapshot() {
    // `clean.ts` must stay quiet. Each exported function in `locks.ts`,
    // `replaced.ts`, `forwarded.ts`, `copied.ts` and `library.ts` lists the lock of
    // the helper it calls, `nested.ts` one for each helper that locks. Each function in
    // `library-plain.ts` and `library-opened.ts` lists its own lock, and so does each
    // in `library-gaps.ts` that opens the transaction and gives a copy to the library.
    // The other forms there and those in `gaps.ts`, `derived.ts` and `changed.ts` keep
    // a gap, as does `readsText` in `library-opened.ts`.
    let root =
        check_json_snapshot::rules_path("postgres-lock-inventory", "fixture", "spread-options");
    let config = |name: &str| (root.clone(), root.join(name));
    let (inventory, option_properties) =
        (config(".no-mistakes.yml"), config("option-properties.yml"));
    let (reason, written_rows) = (config("lock-reason.yml"), config("lock-written-rows.yml"));
    let prelock = config("redundant-prelock.yml");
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
            ("redundant_prelock", prelock.0, prelock.1),
        ],
    );
}

#[test]
fn postgres_spread_options_keep_the_keys_of_an_older_baseline() {
    // `baseline.json` holds the gaps as they were listed before a spread was
    // followed. Each of them is still a gap, so nothing is new and nothing stale.
    let root = check_json_snapshot::rules_path(
        "postgres-lock-inventory",
        "fixture",
        "spread-options-baseline",
    );
    let config = |name: &str| (root.clone(), root.join(name));
    let (inventory, option_properties) =
        (config(".no-mistakes.yml"), config("option-properties.yml"));
    check_json_snapshot::assert_saved_fixture_checked(
        "postgres_spread_options_baseline",
        &[
            ("lock_inventory", inventory.0, inventory.1),
            (
                "lock_inventory_option_properties",
                option_properties.0,
                option_properties.1,
            ),
        ],
        &[],
        true,
        &[],
        &mut |_| {},
    );
}
