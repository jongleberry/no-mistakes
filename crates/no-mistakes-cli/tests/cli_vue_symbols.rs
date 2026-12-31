use crate::common::{fixture, run, stdout};

const REASON: &str =
    "symbols does not support Vue single-file components (.vue). Use dependents to find importers.";

#[test]
fn vue_symbols_batch_keeps_supported_entries_and_names_the_failure_once() {
    let root = fixture("symbols-output");
    let query = |format| {
        run(&[
            "symbols",
            "src/Card.vue",
            "src/a.mts",
            "--root",
            root.to_str().unwrap(),
            "--format",
            format,
        ])
    };
    let output = query("json");
    assert!(!output.status.success());
    let batch: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(batch["files"][0]["path"], "src/a.mts");
    assert_eq!(batch["files"][0]["exports"][0]["name"], "alpha");
    assert_eq!(
        batch["unanalyzed"],
        serde_json::json!([{"file":"src/Card.vue","reason":REASON}])
    );
    let human = query("human");
    assert!(stdout(&human).contains("alpha"));
    let stderr = String::from_utf8_lossy(&human.stderr);
    assert!(
        stderr.contains(&format!("warning: src/Card.vue: {REASON}")),
        "{stderr}"
    );
    assert_eq!(stderr.matches("src/Card.vue:").count(), 1);
}

#[test]
fn vue_symbols_signature_impact_explains_the_unsupported_input() {
    let root = fixture("symbols-output");
    let output = run(&[
        "symbols",
        "src/Card.vue",
        "--root",
        root.to_str().unwrap(),
        "--mode",
        "signature-impact",
        "--symbol",
        "Card",
    ]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(&format!("error: src/Card.vue: {REASON}")),
        "{stderr}"
    );
}

#[test]
fn component_queries_explain_unsupported_markup() {
    let root = fixture("symbols-output");
    for (command, file, kind) in [
        ("symbols", "src/Badge.svelte", "Svelte components (.svelte)"),
        ("dead-exports", "src/Card.vue", "Vue or Svelte components"),
        (
            "dead-exports",
            "src/Badge.svelte",
            "Vue or Svelte components",
        ),
    ] {
        let output = run(&[
            command,
            file,
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
        ]);
        assert_eq!(output.status.code(), Some(2));
        let stderr = String::from_utf8_lossy(&output.stderr);
        let expected = format!(
            "error: {file}: {command} does not support {kind}. Use dependents to find importers."
        );
        assert!(stderr.contains(&expected), "{stderr}");
    }
}

#[test]
fn component_targets_call_sites_explains_unsupported_markup() {
    let root = fixture("symbols-output");
    for file in ["src/Badge.svelte", "src/Card.vue"] {
        let output = run(&[
            "call-sites",
            file,
            "default",
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
        ]);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8_lossy(&output.stderr);
        let expected = format!(
            "error: {file}: call-sites does not support Vue or Svelte components. Use dependents to find importers."
        );
        assert!(stderr.contains(&expected), "{stderr}");
    }
}
