fn check_alone_and_in_a_batch(root: &Path, config: &str) -> (Value, Value) {
    let options = json!({ "root": root, "config": config });
    let standalone =
        crate::check_json_impl(crate::options::test_json_arg(options.to_string())).unwrap();
    let batch = json!({ "root": root, "config": config, "reports": [{ "type": "check" }] });
    let batch =
        analyze_project_json_impl(crate::options::test_json_arg(batch.to_string())).unwrap();
    let batch = parse_json(batch)["reports"][0]["result"].take();
    (parse_json(standalone), batch)
}

fn messages(findings: &Value) -> Vec<&str> {
    let findings = findings.as_array().unwrap().iter();
    findings
        .map(|finding| finding["message"].as_str().unwrap())
        .collect()
}

/// `analyzeProject()` finishes its `check` report apart from `check()`.
#[test]
fn analyze_project_check_shows_entry_messages() {
    let root = repo_fixture(&["test-cases", "config-v2", "rule-entry-message", "fixture"]);
    let own = "Next.js API/server routes are disabled; move server endpoints out of the Next.js app";
    let admin = format!("Ask the admin team: {own}");
    let web = format!("Web routes go through the gateway. {own}");
    for (config, list, expected) in [
        ("shared.yml", "rules", vec![admin.as_str(), admin.as_str()]),
        ("per-scope.yml", "rules", vec![admin.as_str(), web.as_str()]),
        ("advisory.yml", "advisories", vec![admin.as_str(), admin.as_str()]),
        (
            "prefix-match.yml",
            "rules",
            vec![&format!("Next.js: {own}")],
        ),
        (
            "prefix-match-overlapping.yml",
            "rules",
            vec![&format!("Next.js: Move to backend: {own}")],
        ),
    ] {
        let (standalone, batch) = check_alone_and_in_a_batch(&root, config);
        assert_eq!(messages(&batch[list]), expected, "{config}");
        assert_eq!(batch, standalone, "{config}");
    }
}

/// The baseline holds the rule's own text, so the message is added after it.
#[test]
fn analyze_project_check_keeps_baselined_findings_with_entry_messages() {
    let root = repo_fixture(&["test-cases", "check-baseline", "entry-message"]);
    let (standalone, batch) = check_alone_and_in_a_batch(&root, ".no-mistakes.yml");
    let ratchet = &batch["baselineRatchet"];
    assert_eq!(ratchet["new"], json!([]));
    let entry_messages = [
        "Delete unused files: ",
        "Page by key, see the paging guide: ",
        "Web routes go through the gateway: ",
    ];
    for findings in [&batch["advisories"], &ratchet["baselined"]] {
        let mut shown = messages(findings);
        shown.sort_unstable();
        assert_eq!(shown.len(), entry_messages.len(), "{shown:#?}");
        for (text, message) in shown.iter().zip(entry_messages) {
            assert!(text.starts_with(message), "{text}");
        }
    }
    assert_eq!(batch, standalone);
}
