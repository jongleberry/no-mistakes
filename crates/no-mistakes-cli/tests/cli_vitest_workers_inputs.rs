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

fn has_warning(json: &serde_json::Value, warning_type: &str) -> bool {
    json["warnings"]
        .as_array()
        .is_some_and(|list| list.iter().any(|w| w["type"] == warning_type))
}

fn selected_worker(json: &serde_json::Value) -> bool {
    json["selected_tests"]
        .as_array()
        .is_some_and(|list| list.iter().any(|t| t["test_file"] == "test/worker.test.ts"))
}

fn warnings_name_field(json: &serde_json::Value, expected_field: &str) -> bool {
    json["warnings"].as_array().is_some_and(|list| {
        !list.is_empty()
            && list.iter().all(|w| {
                w["message"]
                    .as_str()
                    .is_some_and(|m| m.contains(expected_field) && !m.contains("setupFiles"))
            })
    })
}

fn assert_selected_statically(json: &serde_json::Value, changed: &str, expected_field: &str) {
    assert!(
        json.get("unaccounted_changed_files")
            .is_none_or(|v| v == &serde_json::json!([])),
        "{changed}: {json}"
    );
    assert_eq!(json["fallback_triggered"], false, "{changed}: {json}");
    assert_eq!(
        json["warnings"].as_array().map(Vec::len),
        Some(0),
        "{changed}: {json}"
    );
    assert!(selected_worker(json), "{changed}: {json}");
    let has_field = json["selected_tests"][0]["reasons"][0]["via_details"]
        .as_array()
        .is_some_and(|details| {
            details
                .iter()
                .any(|d| d["type"] == "vitest-setup" && d["field"] == expected_field)
        });
    assert!(has_field, "{changed}: expected {expected_field} in {json}");
}

fn assert_selected_with_fallback(
    json: &serde_json::Value,
    changed: &str,
    expect_config_fallback: bool,
    expected_field: &str,
) {
    assert!(
        json.get("unaccounted_changed_files")
            .is_none_or(|v| v == &serde_json::json!([])),
        "{changed}: {json}"
    );
    assert_eq!(json["fallback_triggered"], true, "{changed}: {json}");
    assert!(selected_worker(json), "{changed}: {json}");
    assert!(
        has_warning(json, "vitest-setup-dynamic"),
        "{changed}: {json}"
    );
    if expect_config_fallback {
        assert!(
            has_warning(json, "test-config-fallback"),
            "{changed}: {json}"
        );
    }
    assert!(
        warnings_name_field(json, expected_field),
        "{changed}: expected {expected_field} (not setupFiles) in {json}"
    );
}

#[test]
fn workers_classic_pool_selects_tests_for_wrangler_main_and_helper() {
    let root = fixture("vitest-workers-wrangler-classic");
    for changed in ["wrangler.jsonc", "src/index.ts", "src/helper.ts"] {
        let (_, json) = run_plan(&root, changed);
        assert_selected_statically(&json, changed, "poolOptions.workers");
    }
}

#[test]
fn workers_plugin_selects_tests_for_wrangler_and_env_main() {
    let root = fixture("vitest-workers-wrangler-plugin");
    for changed in ["wrangler.toml", "src/staging.ts"] {
        let (_, json) = run_plan(&root, changed);
        assert_selected_statically(&json, changed, "cloudflareTest");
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
        assert_selected_with_fallback(&json, changed, false, "poolOptions.workers");
    }
}

#[test]
fn workers_readable_spreads_follow_wrangler_and_env_main() {
    let root = fixture("vitest-workers-wrangler-spreads");
    for changed in ["wrangler.toml", "src/staging.ts"] {
        let (_, json) = run_plan(&root, changed);
        assert_selected_statically(&json, changed, "poolOptions.workers");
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
        assert_selected_with_fallback(&json, changed, true, "poolOptions.workers");
    }
}

#[test]
fn workers_unparseable_and_missing_wrangler_fall_back_and_warn() {
    let unparseable = fixture("vitest-workers-wrangler-unparseable");
    let (_, src_json) = run_plan(&unparseable, "src/index.ts");
    assert_selected_with_fallback(
        &src_json,
        "unparseable src/index.ts",
        true,
        "poolOptions.workers",
    );
    let (_, wrangler_json) = run_plan(&unparseable, "wrangler.jsonc");
    assert_selected_with_fallback(
        &wrangler_json,
        "unparseable wrangler.jsonc",
        false,
        "poolOptions.workers",
    );

    let missing = fixture("vitest-workers-wrangler-missing");
    let (_, missing_src) = run_plan(&missing, "src/index.ts");
    assert_selected_with_fallback(
        &missing_src,
        "missing src/index.ts",
        true,
        "poolOptions.workers",
    );
}

#[test]
fn workers_plugin_spreads_and_const_binding_follow_wrangler_and_env_main() {
    let root = fixture("vitest-workers-wrangler-plugin-spreads");
    for changed in ["wrangler.toml", "src/staging.ts"] {
        let (_, json) = run_plan(&root, changed);
        assert_selected_statically(&json, changed, "cloudflareTest");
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
        assert_selected_with_fallback(&json, changed, true, "cloudflareTest");
    }
}

#[test]
fn workers_namespace_import_and_computed_keys_select_statically() {
    let ns_root = fixture("vitest-workers-wrangler-namespace");
    for changed in ["wrangler.jsonc", "src/index.ts"] {
        let (_, json) = run_plan(&ns_root, changed);
        assert_selected_statically(&json, changed, "cloudflareTest");
    }
    let key_root = fixture("vitest-workers-wrangler-computed-key");
    for changed in ["wrangler.jsonc", "src/index.ts"] {
        let (_, json) = run_plan(&key_root, changed);
        assert_selected_statically(&json, changed, "poolOptions.workers");
    }
}

#[test]
fn workers_replaced_test_drops_old_pool_inputs_but_keeps_plugins() {
    let root = fixture("vitest-workers-wrangler-replaced-test");
    for changed in ["wrangler-plugin.toml", "src/plugin.ts"] {
        let (_, json) = run_plan(&root, changed);
        assert_selected_statically(&json, changed, "cloudflareTest");
    }
    for removed in ["wrangler-pool.toml", "src/pool.ts"] {
        let (_, json) = run_plan(&root, removed);
        assert_eq!(
            json["unaccounted_changed_files"],
            serde_json::json!([removed]),
            "replaced test object should drop base poolOptions: {json}"
        );
        assert_eq!(json["fallback_triggered"], false, "{removed}: {json}");
    }
}

#[test]
fn workers_reassigned_bindings_fall_back_and_warn() {
    let cases = [
        ("spread", "src/new.ts", true, "poolOptions.workers"),
        ("member-write", "src/new.ts", true, "poolOptions.workers"),
        ("pool-options", "src/new.ts", true, "poolOptions.workers"),
        ("workers", "src/new.ts", true, "poolOptions.workers"),
        ("wrangler", "src/new.ts", true, "poolOptions.workers"),
        ("plugin-options", "src/new.ts", true, "cloudflareTest"),
        ("main", "src/new.ts", true, "poolOptions.workers"),
        ("config-path", "src/new.ts", true, "poolOptions.workers"),
        (
            "environment",
            "src/preview.ts",
            false,
            "poolOptions.workers",
        ),
        ("config", "src/new.ts", true, "cloudflareTest"),
    ];
    let mut failures = Vec::new();
    for (case, changed, expect_config_fallback, expected_field) in cases {
        let root = fixture(&format!("vitest-workers-reassigned/{case}"));
        let (_, json) = run_plan(&root, changed);
        let ok = selected_worker(&json)
            && json["fallback_triggered"] == true
            && has_warning(&json, "vitest-setup-dynamic")
            && (!expect_config_fallback || has_warning(&json, "test-config-fallback"))
            && warnings_name_field(&json, expected_field);
        if !ok {
            failures.push(format!("{case} ({changed}): {json}"));
        }
    }
    assert!(
        failures.is_empty(),
        "{} case(s) failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn workers_extending_project_merges_pool_options_per_property() {
    let mut failures = Vec::new();
    let static_cases = [
        ("miniflare", "wrangler.jsonc"),
        ("miniflare", "src/index.ts"),
        ("threads", "wrangler.jsonc"),
        ("threads", "src/index.ts"),
        ("project-main-over-root-wrangler", "wrangler.jsonc"),
        ("project-main-over-root-wrangler", "src/project.ts"),
        ("project-wrangler-over-root-main", "src/root.ts"),
        ("project-wrangler-over-root-main", "wrangler.jsonc"),
    ];
    for (case, changed) in static_cases {
        let root = fixture(&format!("vitest-workers-extends/{case}"));
        let (_, json) = run_plan(&root, changed);
        let ok = json
            .get("unaccounted_changed_files")
            .is_none_or(|v| v == &serde_json::json!([]))
            && json["fallback_triggered"] == false
            && json["warnings"].as_array().map(Vec::len) == Some(0)
            && selected_worker(&json)
            && json["selected_tests"][0]["reasons"][0]["via_details"]
                .as_array()
                .is_some_and(|details| {
                    details
                        .iter()
                        .any(|d| d["type"] == "vitest-setup" && d["field"] == "poolOptions.workers")
                });
        if !ok {
            failures.push(format!("{case} ({changed}): {json}"));
        }
    }
    let unaccounted_cases = [
        ("project-main-over-root-wrangler", "src/root.ts"),
        ("project-wrangler-over-root-main", "src/wrangler.ts"),
    ];
    for (case, changed) in unaccounted_cases {
        let root = fixture(&format!("vitest-workers-extends/{case}"));
        let (_, json) = run_plan(&root, changed);
        let ok = json["unaccounted_changed_files"] == serde_json::json!([changed])
            && json["fallback_triggered"] == false
            && !selected_worker(&json);
        if !ok {
            failures.push(format!("{case} unaccounted ({changed}): {json}"));
        }
    }
    assert!(
        failures.is_empty(),
        "{} case(s) failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn workers_pool_gate_falls_back_on_reassigned_opaque_and_invalidated_pool_options() {
    let mut failures = Vec::new();
    for case in ["reassigned", "opaque-spread", "invalidated"] {
        let root = fixture(&format!("vitest-workers-pool-gate/{case}"));
        let (_, json) = run_plan(&root, "src/new.ts");
        let ok = selected_worker(&json)
            && json["fallback_triggered"] == true
            && has_warning(&json, "vitest-setup-dynamic")
            && has_warning(&json, "test-config-fallback")
            && warnings_name_field(&json, "poolOptions.workers");
        if !ok {
            failures.push(format!("{case}: {json}"));
        }
    }
    assert!(
        failures.is_empty(),
        "{} case(s) failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn workers_local_modules_fall_back_without_warning_non_workers_configs() {
    let mut failures = Vec::new();
    let cases = [
        ("pool-options", "wrangler.jsonc", "poolOptions.workers"),
        ("pool-options", "src/index.ts", "poolOptions.workers"),
        ("reexported-plugin", "wrangler.jsonc", "cloudflareTest"),
        ("reexported-plugin", "src/index.ts", "cloudflareTest"),
        ("built-plugin", "wrangler.jsonc", "cloudflareTest"),
        ("built-plugin", "src/index.ts", "cloudflareTest"),
    ];
    for (case, changed, expected_field) in cases {
        let root = fixture(&format!("vitest-workers-local-modules/{case}"));
        let (_, json) = run_plan(&root, changed);
        let ok = selected_worker(&json)
            && json["fallback_triggered"] == true
            && has_warning(&json, "vitest-setup-dynamic")
            && has_warning(&json, "test-config-fallback")
            && warnings_name_field(&json, expected_field);
        if !ok {
            failures.push(format!("{case} ({changed}): {json}"));
        }
    }
    assert!(
        failures.is_empty(),
        "{} case(s) failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
    let control = fixture("vitest-workers-local-modules/non-workers-control");
    let (_, json) = run_plan(&control, "src/unrelated.ts");
    assert_eq!(json["selected_tests"], serde_json::json!([]), "{json}");
    assert_eq!(json["warnings"], serde_json::json!([]), "{json}");
    assert_eq!(json["fallback_triggered"], false, "{json}");
}

#[test]
fn workers_plugin_spread_argument_falls_back_and_warns() {
    let root = fixture("vitest-workers-plugin-spread-arg");
    for changed in ["wrangler.jsonc", "src/index.ts"] {
        let (_, json) = run_plan(&root, changed);
        assert_selected_with_fallback(&json, changed, true, "cloudflareTest");
    }
}

#[test]
fn workers_and_storybook_plugins_in_one_config_both_select_the_story() {
    let root = fixture("vitest-storybook-workers");
    for (changed, field) in [
        ("src/index.ts", "cloudflareTest"),
        ("wrangler.toml", "cloudflareTest"),
    ] {
        let (_, json) = run_plan(&root, changed);
        let story = &json["selected_tests"][0];
        assert_eq!(story["test_file"], "card.stories.ts", "{changed}: {json}");
        let has_field = story["reasons"][0]["via_details"]
            .as_array()
            .is_some_and(|details| {
                details
                    .iter()
                    .any(|d| d["type"] == "vitest-setup" && d["field"] == field)
            });
        assert!(has_field, "{changed}: expected {field} in {json}");
    }
    let (_, json) = run_plan(&root, ".storybook/main.ts");
    assert_eq!(
        json["selected_tests"][0]["test_file"], "card.stories.ts",
        "{json}"
    );
}
