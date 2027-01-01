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
            ("factory.ts", 3),
            ("factory.ts", 10),
            ("factory.ts", 13),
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

#[test]
fn returned_options_track_exported_and_immediate_calls_and_preserve_unknown_uses() {
    let root = saved("returned-uses");
    let edges = run(&root, &["queues", "edges"]);
    let pairs: Vec<_> = edges
        .as_array()
        .unwrap()
        .iter()
        .map(|edge| (edge["from"].as_str().unwrap(), edge["to"].as_str().unwrap()))
        .collect();
    assert_eq!(
        pairs,
        [
            ("alias.ts", "construct.ts#poster"),
            ("construct.ts#banner", "worker.ts"),
            ("construct.ts#poster", "worker.ts"),
            ("direct.ts", "construct.ts#poster"),
            ("immediate.ts", "construct.ts#banner"),
            ("mixed.ts", "construct.ts#poster"),
        ]
    );
    let check = run(&root, &["queues", "check", "--include-diagnostics"]);
    let findings = check["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{check}");
    assert_eq!(findings[0]["kind"], "unmatched-worker-unresolved-producers");
    assert_eq!(findings[0]["job"], "tile");
    let diagnostics = check["diagnostics"].as_array().unwrap();
    let expected = [
        ("callback.ts", 2),
        ("factory.ts", 1),
        ("mixed.ts", 2),
        ("mutable.ts", 2),
        ("object.ts", 2),
        ("unused.ts", 1),
    ];
    assert_eq!(diagnostics.len(), expected.len(), "{check}");
    for (note, (path, line)) in diagnostics.iter().zip(expected) {
        assert_eq!(note["file"], path);
        assert_eq!(note["line"], line);
        assert_eq!(note["message"], "dynamic or unresolved queue producer");
    }
    let report = plan(&root, "vitest", "worker.ts");
    assert_eq!(planned_tests(&report), ["alias.test.ts"]);
}

#[test]
fn returned_options_keep_checks_at_each_factory_body() {
    let root = saved("returned-checks");
    let check = run(&root, &["queues", "check", "--include-diagnostics"]);
    let findings = check["findings"].as_array().unwrap();
    for (file, line) in [("private.ts", 5), ("exported.ts", 1), ("unused.ts", 1)] {
        for kind in ["debounce-ttl", "unbounded-job-retention"] {
            let matches = findings
                .iter()
                .filter(|f| f["file"] == file && f["line"] == line && f["kind"] == kind);
            assert_eq!(matches.count(), 1, "{kind} at {file}:{line} in {check}");
        }
    }
    assert_eq!(
        findings
            .iter()
            .filter(|f| f["kind"] == "single-flight-ordering")
            .count(),
        1,
        "{check}"
    );
    assert_eq!(findings.len(), 7, "{check}");
}

#[test]
fn returned_options_expose_both_unmatched_jobs() {
    let root = saved("returned-unmatched");
    let check = run(&root, &["queues", "check", "--include-diagnostics"]);
    let findings = check["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 2, "{check}");
    assert_eq!(findings[0]["kind"], "unmatched-producer");
    assert_eq!(findings[0]["job"], "render");
    assert_eq!(findings[1]["kind"], "unmatched-worker");
    assert_eq!(findings[1]["job"], "resize");
    assert_eq!(check["diagnostics"], serde_json::json!([]));
}
