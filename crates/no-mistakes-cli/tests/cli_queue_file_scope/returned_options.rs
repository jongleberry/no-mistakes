use super::{plan, planned_tests, run, saved};

#[test]
fn returned_options_send_reaches_worker_and_selects_test() {
    let root = saved("returned-options");
    let report = plan(&root, "vitest", "worker.ts");
    assert_eq!(planned_tests(&report), ["send.test.ts"]);
    assert_eq!(report["fallback_triggered"], false);
    let related = run(&root, &["queues", "related", "worker.ts"]);
    let edges = run(&root, &["queues", "edges"]);
    let links = edges.as_array().unwrap();
    assert_eq!(links.len(), 12, "{edges}");
    for edge in links {
        assert!(related.as_array().unwrap().contains(edge), "{related}");
    }
    let check = run(&root, &["queues", "check", "--include-diagnostics"]);
    assert_eq!(check["findings"], serde_json::json!([]));
    let warnings: Vec<_> = check["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|note| {
            (
                note["file"].as_str().unwrap(),
                note["line"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        warnings,
        [
            ("more.ts", 12),
            ("more.ts", 14),
            ("uncertain.ts", 5),
            ("uncertain.ts", 7),
            ("uncertain.ts", 11)
        ]
    );
    let deps = run(
        &root,
        &["dependents", "worker.ts", "--relationship", "queue"],
    );
    assert!(
        deps["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["path"] == "send.ts"),
        "{deps}"
    );
}
