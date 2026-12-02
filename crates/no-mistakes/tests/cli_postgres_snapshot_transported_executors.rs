use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn postgres_transported_executors_check_json_snapshot() {
    let root = rules_path(
        "postgres-lock-written-rows-only",
        "fixture",
        "transported-executors",
    );
    let report = assert_saved_fixture_report(
        "postgres_transported_executors",
        &[(
            "callbacks_and_helpers",
            root.clone(),
            root.join(".no-mistakes.yml"),
        )],
        &[],
        &[],
    );
    let report = &report["callbacks_and_helpers"]["report"];
    let sites = |category: &str| {
        report[category]
            .as_array()
            .unwrap()
            .iter()
            .map(|finding| {
                (
                    finding["sourceLine"].as_str().unwrap(),
                    finding["target"].as_str().unwrap(),
                )
            })
            .collect::<std::collections::BTreeSet<_>>()
    };
    assert_eq!(
        sites("advisories"),
        std::collections::BTreeSet::from([
            ("opaque(options);", "identifier-provenance"),
            ("await opaque(q);", "unanalyzable"),
            ("await opaqueExecutor(q);", "unanalyzable"),
            (
                "await q('SELECT id FROM items WHERE id = 3 FOR UPDATE');",
                "unanalyzable"
            ),
            (
                "await q('SELECT id FROM items WHERE id = 4 FOR UPDATE');",
                "unanalyzable"
            ),
            ("await shadowedHelper(q);", "unanalyzable"),
            ("await rollBack(q);", "unanalyzable"),
            (
                "await q('SELECT id FROM items WHERE id = 6 FOR UPDATE');",
                "unanalyzable"
            ),
            ("await writeAcrossCommit(q);", "unanalyzable"),
            ("await prepareTransaction(q);", "unanalyzable"),
            (
                "await q('SELECT id FROM items WHERE id = 8 FOR UPDATE');",
                "unanalyzable"
            ),
            (
                "await q('SELECT id FROM items WHERE id = 9 FOR UPDATE');",
                "unanalyzable"
            ),
            ("await opaque(q); // executor escape before write", "unanalyzable"),
            (
                "await q('SELECT id FROM items WHERE id = 9 FOR UPDATE'); // after opaque call",
                "unanalyzable"
            ),
            (
                "await finishAfterArgument(q, await q('SELECT id FROM items WHERE id = 10 FOR UPDATE'));",
                "unanalyzable"
            ),
            (
                "await q('SELECT id FROM items WHERE id = 11 FOR UPDATE'); // after commit",
                "unanalyzable"
            ),
        ]),
    );
    assert_eq!(
        sites("rules"),
        std::collections::BTreeSet::from([
            (
                "await q(lock); // distinct keys",
                "row-lock-unwritten-relation"
            ),
            (
                "await q('SELECT id FROM items WHERE id = 2 FOR UPDATE');",
                "row-lock-unwritten-relation",
            ),
            (
                "await query('SELECT id FROM items WHERE id = 1 FOR UPDATE');",
                "row-lock-outside-transaction",
            ),
        ]),
    );
    assert!(report["advisories"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| {
            finding["sourceLine"]
                .as_str()
                .is_some_and(|line| line.starts_with("await finishAfterArgument"))
                && finding["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("transaction SQL is unresolved"))
        }));
}
