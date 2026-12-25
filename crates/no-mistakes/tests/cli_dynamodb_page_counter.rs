use std::path::PathBuf;

#[path = "cli_dynamodb_cursor_snapshot.rs"]
mod cli_dynamodb_cursor_snapshot;

#[test]
fn dynamodb_page_counter_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/page-counter");
    let config = root.join(".no-mistakes.yml");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "dynamodb_page_counter",
        &[("page-counter", root, config)],
        &[],
        &[],
    );
    let unbounded: Vec<_> = reports["page-counter"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|rule| rule["message"].as_str().unwrap().starts_with("Unbounded"))
        .map(|rule| {
            (
                rule["file"].as_str().unwrap(),
                rule["line"].as_u64().unwrap(),
            )
        })
        .collect();
    // The counter's name does not matter. A counter that never grows, one that
    // is reset, a loop without a limit and one that writes its limit stay unbounded.
    // A callback's own names are no write, even with the name of the counter or the
    // limit. Its writes to captured names are, and so are the writes of a pattern.
    // `limits.rs` moves the limit in a bare `loop`, with each assigning operator
    // and through `&mut`. A loop keeps its limit when the write is in a block that
    // leaves it, also by `break 'pages` or in the value of a `break`, unless a
    // `continue` passes through the finalizer that writes. A `break` that ends only
    // an inner loop or a labeled block does not leave it.
    assert_eq!(
        unbounded,
        [
            ("src/limits.rs", 104),
            ("src/limits.rs", 115),
            ("src/limits.rs", 126),
            ("src/limits.rs", 137),
            ("src/limits.rs", 148),
            ("src/limits.rs", 159),
            ("src/limits.rs", 18),
            ("src/limits.rs", 218),
            ("src/limits.rs", 314),
            ("src/limits.rs", 334),
            ("src/limits.rs", 34),
            ("src/limits.rs", 364),
            ("src/limits.rs", 4),
            ("src/limits.rs", 48),
            ("src/limits.rs", 62),
            ("src/limits.rs", 79),
            ("src/limits.rs", 93),
            ("src/pages.rs", 100),
            ("src/pages.rs", 119),
            ("src/pages.rs", 130),
            ("src/pages.rs", 141),
            ("src/pages.rs", 170),
            ("src/pages.rs", 182),
            ("src/pages.rs", 195),
            ("src/pages.rs", 206),
            ("src/pages.rs", 25),
            ("src/pages.rs", 34),
            ("src/pages.rs", 46),
            ("src/pages.rs", 57),
            ("src/pages.rs", 89),
            ("src/pages.ts", 140),
            ("src/pages.ts", 150),
            ("src/pages.ts", 159),
            ("src/pages.ts", 170),
            ("src/pages.ts", 201),
            ("src/pages.ts", 212),
            ("src/pages.ts", 237),
            ("src/pages.ts", 27),
            ("src/pages.ts", 36),
            ("src/pages.ts", 47),
            ("src/pages.ts", 58),
            ("src/pages.ts", 68),
            ("src/pages.ts", 78),
            ("src/pages.ts", 92),
        ]
    );
    let batches: Vec<_> = reports["page-counter"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|rule| rule["file"].as_str().unwrap().starts_with("src/batches"))
        .map(|rule| {
            (
                rule["file"].as_str().unwrap(),
                rule["line"].as_u64().unwrap(),
                rule["target"].as_str().unwrap(),
            )
        })
        .collect();
    // A counted batch retry has a limit too. The loop that waits between its
    // tries is not reported, with or without jitter, and neither is a loop whose
    // callback, bare `loop` or mutable reference rebuilds the request. A callback
    // that only writes its own parameter resends the full batch. So does a loop
    // beside a bare `loop` that writes nothing, one that writes the request only
    // on its way out, and one that changes the items in place.
    assert_eq!(
        batches,
        [
            ("src/batches.rs", 103, "unbounded-retry-loop"),
            ("src/batches.rs", 143, "unbounded-retry-loop"),
            ("src/batches.rs", 157, "unbounded-retry-loop"),
            ("src/batches.rs", 25, "unbounded-retry-loop"),
            ("src/batches.rs", 4, "immediate-retry"),
            ("src/batches.rs", 73, "unbounded-retry-loop"),
            ("src/batches.rs", 83, "unbounded-retry-loop"),
            ("src/batches.rs", 95, "unbounded-retry-loop"),
            ("src/batches.ts", 29, "unbounded-retry-loop"),
            ("src/batches.ts", 78, "unbounded-retry-loop"),
            ("src/batches.ts", 8, "immediate-retry"),
            ("src/batches.ts", 97, "unbounded-retry-loop"),
        ]
    );
    // A `let` with a type is followed outside a loop too.
    let dropped: Vec<_> = reports["page-counter"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|rule| rule["target"] == "dropped-continuation-token")
        .map(|rule| {
            (
                rule["file"].as_str().unwrap(),
                rule["line"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(dropped, [("src/pages.rs", 228)]);
}
