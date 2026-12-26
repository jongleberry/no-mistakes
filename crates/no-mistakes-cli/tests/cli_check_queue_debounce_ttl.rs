use std::path::PathBuf;

#[test]
fn queue_debounce_ttl_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop/debounce-ttl/fixture");
    let getters_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop/debounce-ttl-getters/fixture");
    let followups_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop/debounce-ttl-followups/fixture");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_debounce_ttl",
        &[
            ("debounce-ttl", root.clone(), root.join(".no-mistakes.yml")),
            (
                "debounce-ttl-getters",
                getters_root.clone(),
                getters_root.join(".no-mistakes.yml"),
            ),
            (
                "debounce-ttl-followups",
                followups_root.clone(),
                followups_root.join(".no-mistakes.yml"),
            ),
        ],
        &[],
        &[],
    );
    let report = &reports["debounce-ttl"]["report"];
    assert_eq!(reports["debounce-ttl"]["exitCode"], 1);
    let findings = report["queues"].as_array().unwrap();
    assert!(!findings.is_empty());
    assert!(
        findings.iter().all(|f| f["kind"] == "debounce-ttl"),
        "{findings:?}"
    );
    assert!(
        findings.iter().all(|f| f["file"] != "suppressed.ts"),
        "suppressed calls should not be reported: {findings:?}"
    );
    assert_eq!(report["warnings"], serde_json::json!([]));

    assert_eq!(reports["debounce-ttl-getters"]["exitCode"], 1);
    let getter_findings = reports["debounce-ttl-getters"]["report"]["queues"]
        .as_array()
        .unwrap();
    let getter_jobs: Vec<_> = getter_findings
        .iter()
        .filter_map(|f| f["job"].as_str())
        .collect();
    assert_eq!(
        getter_jobs,
        vec!["getter-replaced-by-spread", "getter-then-literals"]
    );

    assert_eq!(reports["debounce-ttl-followups"]["exitCode"], 1);
    let followup_jobs: Vec<_> = reports["debounce-ttl-followups"]["report"]["queues"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["job"].as_str())
        .collect();
    assert_eq!(
        followup_jobs,
        vec![
            "alias-mode-finding",
            "merged-ns-private-finding",
            "namespace-shadowed-opts-finding",
            "outer-mode-finding",
            "shared-child",
            "template-mode-finding",
        ]
    );
}

#[test]
fn queue_debounce_ttl_dynamic_options_are_diagnostic_detail() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop/debounce-ttl-dynamic/fixture");
    let run_check = |jobs, flags: &[&str]| {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["--lock-timeout", "0", "--jobs", jobs, "queues", "--root"])
            .arg(&root)
            .args(["--format", "json", "check"])
            .args(flags)
            .output()
            .unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(output.status.success(), "{stderr}");
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        (report, stderr)
    };

    let (findings, stderr) = run_check("1", &[]);
    assert_eq!(findings, serde_json::json!([]));
    assert!(!stderr.contains("debounce-ttl"), "{stderr}");

    let (mut details, _) = run_check("1", &["--include-diagnostics"]);
    let (parallel_details, _) = run_check("2", &["--include-diagnostics"]);
    assert_eq!(parallel_details, details);
    crate::check_json_snapshot::source_lines::add_source_lines(&mut details, &root, &root);
    details.sort_all_objects();
    insta::with_settings!({
        snapshot_path => "common/snapshots",
        prepend_module_to_snapshot => false,
        omit_expression => true,
    }, {
        insta::assert_snapshot!(
            "queue_debounce_ttl_dynamic_options",
            format!("{}\n", serde_json::to_string_pretty(&details).unwrap())
        );
    });
}
