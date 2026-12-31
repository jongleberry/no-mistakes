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
            "--full-suite-threshold",
            "off",
            "--report-size-limit",
            "off",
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

fn has_warning(json: &serde_json::Value, warning_type: &str) -> bool {
    json["warnings"]
        .as_array()
        .is_some_and(|list| list.iter().any(|w| w["type"] == warning_type))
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

#[test]
fn workers_computed_env_follows_all_mains_and_warns() {
    let root = fixture("vitest-workers-wrangler-computed-env");
    for changed in [
        "wrangler.toml",
        "src/index.ts",
        "src/staging.ts",
        "src/staging-helper.ts",
        "src/preview.ts",
    ] {
        let (_, json) = run_plan(&root, changed);
        assert_selected_or_fallback(&json, changed);
        assert_eq!(json["fallback_triggered"], true, "{changed}: {json}");
        assert!(
            has_warning(&json, "vitest-setup-dynamic"),
            "{changed}: {json}"
        );
    }
}

#[test]
fn workers_readable_spreads_follow_wrangler_and_env_main() {
    let root = fixture("vitest-workers-wrangler-spreads");
    for changed in ["wrangler.toml", "src/staging.ts"] {
        let (_, json) = run_plan(&root, changed);
        assert_selected_or_fallback(&json, changed);
        assert_eq!(json["fallback_triggered"], false, "{changed}: {json}");
        assert_eq!(
            json["warnings"].as_array().map(Vec::len),
            Some(0),
            "{changed}: {json}"
        );
    }
    let (_, default_main) = run_plan(&root, "src/index.ts");
    assert_eq!(
        default_main["unaccounted_changed_files"],
        serde_json::json!(["src/index.ts"]),
        "env.staging overrides main: {default_main}"
    );
}

#[test]
fn workers_opaque_spread_falls_back_and_warns() {
    let root = fixture("vitest-workers-wrangler-spread-opaque");
    for changed in ["src/index.ts", "wrangler.jsonc"] {
        let (_, json) = run_plan(&root, changed);
        assert_selected_or_fallback(&json, changed);
        assert_eq!(json["fallback_triggered"], true, "{changed}: {json}");
        assert!(
            has_warning(&json, "vitest-setup-dynamic")
                && has_warning(&json, "test-config-fallback"),
            "{changed}: {json}"
        );
    }
}

#[test]
fn workers_unparseable_wrangler_falls_back_and_warns() {
    let root = fixture("vitest-workers-wrangler-unparseable");
    let (_, src_json) = run_plan(&root, "src/index.ts");
    assert_selected_or_fallback(&src_json, "src/index.ts");
    assert_eq!(src_json["fallback_triggered"], true, "{src_json}");
    assert!(
        has_warning(&src_json, "vitest-setup-dynamic")
            && has_warning(&src_json, "test-config-fallback"),
        "{src_json}"
    );

    let (_, wrangler_json) = run_plan(&root, "wrangler.jsonc");
    assert_selected_or_fallback(&wrangler_json, "wrangler.jsonc");
    assert_eq!(wrangler_json["fallback_triggered"], true, "{wrangler_json}");
    assert!(
        has_warning(&wrangler_json, "vitest-setup-dynamic"),
        "{wrangler_json}"
    );
}

#[test]
fn workers_plugin_spreads_and_const_binding_follow_wrangler_and_env_main() {
    let root = fixture("vitest-workers-wrangler-plugin-spreads");
    for changed in ["wrangler.toml", "src/staging.ts"] {
        let (_, json) = run_plan(&root, changed);
        assert_selected_or_fallback(&json, changed);
        assert_eq!(json["fallback_triggered"], false, "{changed}: {json}");
        assert_eq!(
            json["warnings"].as_array().map(Vec::len),
            Some(0),
            "{changed}: {json}"
        );
    }
    let (_, default_main) = run_plan(&root, "src/index.ts");
    assert_eq!(
        default_main["unaccounted_changed_files"],
        serde_json::json!(["src/index.ts"]),
        "env.staging overrides main: {default_main}"
    );
}

#[test]
fn workers_plugin_opaque_spread_falls_back_and_warns() {
    let root = fixture("vitest-workers-wrangler-plugin-opaque");
    for changed in ["src/index.ts", "wrangler.jsonc"] {
        let (_, json) = run_plan(&root, changed);
        assert_selected_or_fallback(&json, changed);
        assert_eq!(json["fallback_triggered"], true, "{changed}: {json}");
        assert!(
            has_warning(&json, "vitest-setup-dynamic")
                && has_warning(&json, "test-config-fallback"),
            "{changed}: {json}"
        );
    }
}
