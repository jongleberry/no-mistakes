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

#[test]
fn returned_options_preserve_plain_literal_and_unknown_priority() {
    let root = saved("returned-priorities");
    let check = run(&root, &["queues", "check", "--include-diagnostics"]);
    let findings = check["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 3, "{check}");
    for job in ["cut", "blend", "print"] {
        assert!(
            findings
                .iter()
                .any(|f| f["kind"] == "mixed-priority" && f["job"] == job),
            "{check}"
        );
    }
    assert!(
        check["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["line"] == 15 && d["message"].as_str().unwrap().contains("priority")),
        "{check}"
    );
}

#[test]
fn returned_options_check_matches_queue_check_for_variable_argument() {
    let root = saved("returned-scope");
    let single = run(&root, &["queues", "check"]);
    let all = run(&root, &["check"]);
    assert_eq!(single.as_array().unwrap().len(), 2);
    assert_eq!(all["queues"].as_array().unwrap().len(), 2, "{all}");
    for (i, path) in ["caller.ts", "empty.ts"].into_iter().enumerate() {
        assert_eq!(single[i]["kind"], "unmatched-producer");
        assert_eq!(single[i]["file"], path);
        for field in ["kind", "file", "line", "job", "message"] {
            assert_eq!(single[i][field], all["queues"][i][field], "{field}");
        }
    }
}

#[test]
fn returned_options_imported_senders_connect_their_enclosing_workers() {
    let check = run(&saved("returned-cycle"), &["queues", "check"]);
    assert_eq!(check.as_array().unwrap().len(), 1, "{check}");
    assert_eq!(check[0]["kind"], "queue-cycle");
    assert!(check[0]["message"]
        .as_str()
        .unwrap()
        .contains("draft -> proof -> draft"));
}

#[test]
fn returned_options_check_required_keys_even_with_a_priority() {
    let check = run(&saved("returned-required"), &["queues", "check"]);
    let missing: Vec<_> = check
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["kind"] == "missing-job-option")
        .collect();
    assert_eq!(missing.len(), 1, "{check}");
    assert_eq!(missing[0]["job"], "fold");
    assert_eq!(missing[0]["line"], 5);
}

#[test]
fn returned_options_check_job_ids_and_active_job_reuse_at_invocation() {
    let check = run(
        &saved("returned-evidence"),
        &["queues", "check", "--include-diagnostics"],
    );
    assert!(
        check["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["line"] == 8
                && d["message"]
                    .as_str()
                    .unwrap()
                    .contains("self-dedup-enqueue")),
        "{check}"
    );
    let findings = check["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 3, "{check}");
    for (line, kind) in [
        (3, "invalid-job-id"),
        (5, "self-dedup-enqueue"),
        (6, "self-dedup-enqueue"),
    ] {
        assert!(
            findings
                .iter()
                .any(|f| f["line"] == line && f["kind"] == kind && f["file"] == "workers.ts"),
            "{check}"
        );
    }
}

#[test]
fn returned_options_respect_queue_defaults_static_spreads_and_open_options() {
    let check = run(
        &saved("returned-defaults"),
        &["queues", "check", "--include-diagnostics"],
    );
    assert_eq!(check["findings"], serde_json::json!([]), "{check}");
    assert!(
        check["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["line"] == 10 && d["message"].as_str().unwrap().contains("job options")),
        "{check}"
    );
}

#[test]
fn returned_options_seed_playwright_imported_sender_outside_the_route_closure() {
    let root = saved("returned-scope");
    let plan = run(
        &root,
        &[
            "tests",
            "plan",
            "playwright",
            "--full-suite-threshold=off",
            "--changed-file",
            "factory.ts",
            "--config",
            "routes.yml",
        ],
    );
    // The route imports none of construct.ts, caller.ts or empty.ts.
    // The no-argument call reaches the construction through a barrel.
    assert_eq!(plan["inventory"]["sources"]["explicit_inputs"], 3, "{plan}");
    assert_eq!(plan["inventory"]["sources"]["imports"], 1, "{plan}");
}

#[test]
fn returned_options_keep_unrelated_imports_outside_the_playwright_route_closure() {
    let report = plan(&saved("returned-unrelated"), "playwright", "factory.ts");
    assert_eq!(
        report["inventory"]["sources"]["explicit_inputs"], 0,
        "{report}"
    );
}
