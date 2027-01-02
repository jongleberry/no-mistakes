use std::{collections::BTreeMap, path::PathBuf, process::Command};

fn hop(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop")
        .join(name)
        .join("fixture")
}

fn queues_json(name: &str, command: &str) -> serde_json::Value {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "--lock-timeout",
            "0",
            "--jobs",
            "1",
            "queues",
            "--root",
            hop(name).to_str().unwrap(),
            "--format",
            "json",
            command,
        ])
        .output()
        .expect("queues command");
    serde_json::from_slice(&output.stdout).expect("queues json")
}

#[test]
fn queue_export_origin_reports_the_default_reexport_and_not_the_false_names() {
    let check = queues_json("default-reexport", "check");
    let jobs = check
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["kind"] == "missing-job-option")
        .map(|row| row["job"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(jobs, ["assign"], "{check}");
    let edges = queues_json("default-reexport", "edges");
    assert!(edges.to_string().contains("assign"), "{edges}");

    for name in ["explicit-export-wins", "private-queue-export"] {
        let check = queues_json(name, "check");
        assert!(
            check
                .as_array()
                .unwrap()
                .iter()
                .all(|row| row["kind"] != "missing-job-option"),
            "{name}: {check}"
        );
        let edges = queues_json(name, "edges");
        assert!(!edges.to_string().contains("row"), "{name} edges: {edges}");
        if name == "private-queue-export" {
            assert!(edges.to_string().contains("pack"), "{name} edges: {edges}");
        }
    }
}

#[test]
fn queue_lexical_and_flow_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/queue-lexical-and-flow");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_lexical_and_flow",
        &[("default", root, PathBuf::new())],
        &[],
        &[],
    );
    let queues = reports["default"]["report"]["queues"].as_array().unwrap();
    let labels = queues
        .iter()
        .filter(|row| row["kind"] == "invalid-job-id")
        .map(|row| (row["line"].as_u64().unwrap(), row["job"].as_str()))
        .collect::<BTreeMap<_, _>>();
    assert_eq!(
        labels,
        BTreeMap::from([
            (11, Some("nested")),
            (12, Some("nested")),
            (13, Some("nested")),
            (14, Some("nested")),
            (15, Some("nested")),
            (19, None),
            (20, None),
            (21, None),
            (22, None),
            (23, None),
            (27, Some("forward")),
            (30, Some("outer")),
        ])
    );
    let mut missing = queues
        .iter()
        .filter(|row| row["kind"] == "missing-job-option")
        .map(|row| (row["file"].as_str().unwrap(), row["job"].as_str().unwrap()))
        .collect::<Vec<_>>();
    missing.sort_unstable();
    assert_eq!(missing, [("flow.ts", "left"), ("flow.ts", "paint-child")]);
}

fn check_json(name: &str) -> (Option<i32>, serde_json::Value) {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "--lock-timeout",
            "0",
            "--jobs",
            "1",
            "check",
            "--root",
            hop(name).to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .expect("check command");
    let json = serde_json::from_slice(&output.stdout).expect("check json");
    (output.status.code(), json)
}

#[test]
fn inline_default_barrel_stays_unresolved_without_false_findings() {
    let (code, check) = check_json("inline-default-barrel");
    assert_eq!(code, Some(0), "{check}");
    assert_eq!(check["queues"], serde_json::json!([]), "{check}");

    let queues = queues_json("inline-default-barrel", "check");
    let rows = queues.as_array().unwrap();
    assert!(
        rows.iter().all(|row| !matches!(
            row["kind"].as_str(),
            Some("missing-job-option" | "unmatched-producer")
        )),
        "{queues}"
    );
}

#[test]
fn namespace_member_export_keeps_queue_origin_for_missing_options() {
    let (code, check) = check_json("namespace-member-reexport");
    assert_eq!(code, Some(1), "{check}");
    let rows = check["queues"].as_array().unwrap();
    let finding = rows
        .iter()
        .find(|row| row["kind"] == "missing-job-option" && row["job"] == "ship")
        .unwrap_or_else(|| panic!("missing ship finding: {check}"));
    assert_eq!(finding["file"], "src/use.ts", "{check}");
    assert_eq!(finding["queueFile"], "src/warehouse.ts", "{check}");
}

#[test]
fn default_export_list_queue_resolves_for_configured_enqueue_wrapper() {
    let (code, check) = check_json("default-export-list-wrapper");
    assert_eq!(code, Some(1), "{check}");
    let rows = check["queues"].as_array().unwrap();
    assert!(
        rows.iter().all(|row| row["kind"] != "unmatched-producer"),
        "{check}"
    );
    let finding = rows
        .iter()
        .find(|row| row["kind"] == "missing-job-option" && row["job"] == "send")
        .unwrap_or_else(|| panic!("missing send finding: {check}"));
    assert_eq!(finding["file"], "src/use.ts", "{check}");
    assert_eq!(finding["queueFile"], "src/queue.ts", "{check}");
    assert_eq!(finding["queueName"], "jobs", "{check}");

    let edges = queues_json("default-export-list-wrapper", "edges");
    assert_eq!(
        edges,
        serde_json::json!([
            {"from": "src/queue.ts#send", "to": "src/worker.ts", "kind": "queue-worker"},
            {"from": "src/use.ts", "to": "src/queue.ts#send", "kind": "queue-enqueue"},
        ]),
        "{edges}"
    );
}

#[test]
fn default_private_alias_resolves_for_default_and_namespace_imports() {
    let check = queues_json("default-private-alias", "check");
    let mut found = check
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["kind"] == "missing-job-option")
        .map(|row| {
            (
                row["queueFile"].as_str().unwrap().to_owned(),
                row["queueName"].as_str().unwrap().to_owned(),
                row["job"].as_str().unwrap().to_owned(),
            )
        })
        .collect::<Vec<_>>();
    found.sort();
    assert_eq!(
        found,
        [
            (
                "src/legacy/riders.ts".to_owned(),
                "riders".to_owned(),
                "assign".to_owned()
            ),
            (
                "src/queues.ts".to_owned(),
                "orders".to_owned(),
                "place".to_owned()
            ),
        ],
        "{check}"
    );
}

#[test]
fn private_imported_queue_alias_does_not_shadow_facade_or_star_exports() {
    let check = queues_json("private-queue-alias", "check");
    let mut found = check
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["kind"] == "missing-job-option")
        .map(|row| {
            (
                row["queueName"].as_str().unwrap().to_owned(),
                row["job"].as_str().unwrap().to_owned(),
            )
        })
        .collect::<Vec<_>>();
    found.sort();
    assert_eq!(
        found,
        [
            ("real-parcels".to_owned(), "aliasStar".to_owned()),
            ("shipping".to_owned(), "aliasDefault".to_owned()),
            ("shipping".to_owned(), "aliasNamed".to_owned()),
        ],
        "{check}"
    );
}

#[test]
fn default_enqueue_wrapper_keeps_named_alias_and_blocks_mutated_import() {
    let check = queues_json("default-enqueue-wrapper", "check");
    let mut jobs = check
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["kind"] == "missing-job-option")
        .map(|row| row["job"].as_str().unwrap())
        .collect::<Vec<_>>();
    jobs.sort_unstable();
    assert_eq!(jobs, ["notify", "send"], "{check}");
}

fn missing_options_pairs(name: &str) -> Vec<(String, String)> {
    let check = queues_json(name, "check");
    let mut found = check
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["kind"] == "missing-job-option")
        .map(|row| {
            (
                row["queueName"].as_str().unwrap().to_owned(),
                row["job"].as_str().unwrap().to_owned(),
            )
        })
        .collect::<Vec<_>>();
    found.sort();
    found
}

#[test]
fn inline_default_held_export_resolves_named_and_barrel_holders() {
    assert_eq!(
        missing_options_pairs("inline-default-held-export"),
        [
            ("parcels".to_owned(), "viaBarrelConst".to_owned()),
            ("parcels".to_owned(), "viaBarrelList".to_owned()),
            ("parcels".to_owned(), "viaConst".to_owned()),
            ("parcels".to_owned(), "viaHeldAgain".to_owned()),
            ("parcels".to_owned(), "viaList".to_owned()),
            ("parcels".to_owned(), "viaPlainList".to_owned()),
        ]
    );
}

#[test]
fn local_shadow_inside_function_does_not_redirect_exported_queue() {
    assert_eq!(
        missing_options_pairs("local-shadow-export"),
        [
            ("default-jobs".to_owned(), "asDefault".to_owned()),
            ("jobs".to_owned(), "direct".to_owned()),
            ("listed-jobs".to_owned(), "listed".to_owned()),
        ]
    );
}

#[test]
fn queue_required_options_resolved_receiver_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/queue-required-resolution");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_required_options_resolved_receiver",
        &[("resolution", root.clone(), PathBuf::new())],
        &[],
        &[],
    );
    let report = &reports["resolution"]["report"];
    let findings = report["queues"].as_array().unwrap();
    assert_eq!(findings.len(), 3);
    for (job, file, message) in [
        (
            "real-bulk",
            "queue-primary.ts",
            "job options missing backoff",
        ),
        (
            "real-scheduler",
            "queue-secondary.ts",
            "job options missing attempts",
        ),
        (
            "real-local-scheduler",
            "queue-primary.ts",
            "job options missing backoff",
        ),
    ] {
        let finding = findings
            .iter()
            .find(|finding| finding["job"] == job)
            .unwrap();
        assert_eq!(finding["kind"], "missing-job-option");
        assert_eq!(finding["queueFile"], file);
        assert_eq!(finding["message"], message);
    }
    assert_eq!(
        report["warnings"],
        serde_json::json!([
            r#"queues-check: enqueue.ts:11 mixed-priority was not judged for queue "shared" because the flow queue has multiple definition files"#,
            r#"queues-check: enqueue.ts:15 mixed-priority was not judged for queue "shared" because the flow queue has multiple definition files"#,
            r#"queues-check: enqueue.ts:16 mixed-priority was not judged for queue "shared" because the flow queue has multiple definition files"#,
        ])
    );
    let advisories = report["advisories"].as_array().unwrap();
    assert_eq!(advisories.len(), 2, "{advisories:?}");
    assert_eq!(advisories[0]["line"], 15);
    assert_eq!(advisories[1]["line"], 17);
    for advisory in advisories {
        assert_eq!(advisory["rule"], "queues-check");
        assert_eq!(advisory["target"], "unanalyzable");
    }

    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "--lock-timeout",
            "0",
            "--jobs",
            "1",
            "queues",
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
            "check",
            "--include-diagnostics",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        report["diagnostics"],
        serde_json::json!([
            {
                "file": "enqueue.ts",
                "line": 9,
                "message": "dynamic or unresolved queue producer",
                "severity": "warning"
            },
            {
                "file": "enqueue.ts",
                "line": 11,
                "message": "mixed-priority was not judged for queue \"shared\" because the flow queue has multiple definition files",
                "severity": "warning"
            },
            {
                "file": "enqueue.ts",
                "line": 15,
                "message": "job options were not judged because defaultJobOptions is ambiguous across multiple queue definitions",
                "severity": "warning"
            },
            {
                "file": "enqueue.ts",
                "line": 15,
                "message": "mixed-priority was not judged for queue \"shared\" because the flow queue has multiple definition files",
                "severity": "warning"
            },
            {
                "file": "enqueue.ts",
                "line": 16,
                "message": "mixed-priority was not judged for queue \"shared\" because the flow queue has multiple definition files",
                "severity": "warning"
            },
            {
                "file": "enqueue.ts",
                "line": 17,
                "message": "job options were not judged because defaultJobOptions is ambiguous across multiple queue definitions",
                "severity": "warning"
            }
        ])
    );
}

#[test]
fn queue_check_finishes_on_mutually_exported_members() {
    let check = queues_json("export-member-cycle", "check");
    insta::assert_snapshot!(serde_json::to_string_pretty(&check).unwrap());
}
