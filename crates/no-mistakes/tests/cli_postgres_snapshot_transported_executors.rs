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
            (
                "await q(sql`SELECT id FROM items WHERE id = ${id} FOR UPDATE`);",
                "unanalyzable",
            ),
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
            (
                "await q('SELECT id FROM items WHERE id = 6 FOR UPDATE');",
                "unanalyzable"
            ),
            (
                "await q('SELECT id FROM items WHERE id = 19 FOR UPDATE');",
                "unanalyzable",
            ),
            (
                "await q('SELECT id FROM items WHERE id = 20 FOR UPDATE');",
                "unanalyzable",
            ),
            (
                "await q('SELECT id FROM items WHERE id = $1 FOR UPDATE', [(await write('COMMIT', { query: q }), id)]);",
                "unanalyzable",
            ),
            (
                "await q('SELECT id FROM items WHERE id = 23 FOR UPDATE');",
                "unanalyzable",
            ),
            ("await q(\"PREPARE TRANSACTION 'queued'\");", "unanalyzable"),
            (
                "await q('SELECT id FROM items WHERE id = 25 FOR UPDATE');",
                "unanalyzable",
            ),
            ("await rollBack(q);", "unanalyzable"),
            ("await writeAcrossCommit(q);", "unanalyzable"),
            (
                "await q('SELECT id FROM items WHERE id = 14 FOR UPDATE');",
                "unanalyzable",
            ),
            (
                "await q('SELECT id FROM items WHERE id = 15 FOR UPDATE');",
                "unanalyzable",
            ),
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
            (
                "await q('SELECT id FROM items WHERE id = $1 FOR UPDATE', [(await finishTransaction(q), id)]);",
                "unanalyzable"
            ),
            (
                "await q('SELECT id FROM items WHERE id = $1 FOR UPDATE', [(await finishAfterArgument(q, id), id)]);",
                "unanalyzable"
            ),
            ("await lockAcrossCommit(q, q);", "unanalyzable"),
        ]),
    );
    assert_eq!(
        sites("rules"),
        std::collections::BTreeSet::from([
            ("await lockLocally(q, 17);", "row-lock-unwritten-relation"),
            (
                "await q(lock); // distinct literal keys",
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
    let advisories = report["advisories"].as_array().unwrap();
    for (site, reason) in [
        ("id = 19 FOR UPDATE", "transaction membership is unresolved"),
        ("id = 20 FOR UPDATE", "transaction membership is unresolved"),
        (
            "[(await write('COMMIT'",
            "transaction membership is unresolved",
        ),
        ("id = 23 FOR UPDATE", "transaction membership is unresolved"),
        (
            "PREPARE TRANSACTION 'queued'",
            "executed SQL cannot be recovered completely",
        ),
        ("id = 25 FOR UPDATE", "transaction membership is unresolved"),
        ("await rollBack", "transaction membership is unresolved"),
        ("id = 14 FOR UPDATE", "transaction SQL is unresolved"),
        ("id = 15 FOR UPDATE", "transaction membership is unresolved"),
        ("await finishAfterArgument", "transaction SQL is unresolved"),
        (
            "[(await finishTransaction(q), id)]",
            "transaction membership is unresolved",
        ),
        (
            "[(await finishAfterArgument(q, id), id)]",
            "transaction membership is unresolved",
        ),
        (
            "await lockAcrossCommit",
            "transaction membership is unresolved",
        ),
    ] {
        assert!(
            advisories.iter().any(|finding| {
                finding["sourceLine"].as_str().unwrap().contains(site)
                    && finding["message"].as_str().unwrap().contains(reason)
            }),
            "{site}: {advisories:?}"
        );
    }
}
