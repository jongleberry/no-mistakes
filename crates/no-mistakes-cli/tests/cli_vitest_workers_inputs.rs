use std::path::PathBuf;
use std::process::{Command, Output};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes"))
}

fn fixture(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan")
            .join(name),
    )
}

fn run_plan(root: &std::path::Path, changed: &str) -> (Output, serde_json::Value) {
    let output = Command::new(bin())
        .args([
            "--lock-timeout",
            "0",
            "tests",
            "plan",
            "vitest",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            changed,
            "--format",
            "json",
        ])
        .output()
        .expect("no-mistakes should run");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json = serde_json::from_slice(&output.stdout).expect("valid json output");
    (output, json)
}

fn assert_selected_or_fallback(json: &serde_json::Value, changed: &str) {
    assert!(
        json.get("unaccounted_changed_files")
            .is_none_or(|v| v == &serde_json::json!([])),
        "{changed}: {json}"
    );
    let selected = json["selected_tests"].as_array().unwrap();
    let fallback = json["fallback_triggered"].as_bool().unwrap();
    assert!(
        fallback
            || selected
                .iter()
                .any(|t| t["test_file"] == "test/worker.test.ts"),
        "{changed}: {json}"
    );
}

#[test]
fn workers_classic_pool_selects_tests_for_wrangler_main_and_helper() {
    let root = fixture("vitest-workers-wrangler-classic");
    for changed in ["wrangler.jsonc", "src/index.ts", "src/helper.ts"] {
        let (_, json) = run_plan(&root, changed);
        assert_selected_or_fallback(&json, changed);
    }
}

#[test]
fn workers_plugin_selects_tests_for_wrangler_and_env_main() {
    let root = fixture("vitest-workers-wrangler-plugin");
    for changed in ["wrangler.toml", "src/staging.ts"] {
        let (_, json) = run_plan(&root, changed);
        assert_selected_or_fallback(&json, changed);
    }
    let (_, default_main) = run_plan(&root, "src/index.ts");
    assert_eq!(
        default_main["unaccounted_changed_files"],
        serde_json::json!(["src/index.ts"]),
        "env.staging overrides main: {default_main}"
    );
}
