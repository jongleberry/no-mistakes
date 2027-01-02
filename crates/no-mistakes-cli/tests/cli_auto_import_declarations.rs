use crate::gitignore_fixture;
use serde_json::{json, Value};
use std::process::Command;

fn query(args: &[&str]) -> Value {
    query_in("auto-import-declarations", args)
}

fn query_in(name: &str, args: &[&str]) -> Value {
    query_config(name, args, None)
}

fn query_config(name: &str, args: &[&str], config: Option<&str>) -> Value {
    let fixture = gitignore_fixture::materialize(name);
    if let Some(config) = config {
        std::fs::copy(
            fixture.path().join(config),
            fixture.path().join(".no-mistakes.yml"),
        )
        .unwrap();
    }
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .current_dir(fixture.path())
        .args(args)
        .args(["--root", ".", "--format", "json"])
        .output()
        .unwrap();
    let warnings = String::from_utf8(output.stderr).unwrap();
    let expected = i32::from(
        args == ["dead-exports", HELPERS]
            || (args[0] == "dead-exports" && config == Some("missing.yml")),
    );
    assert_eq!(output.status.code(), Some(expected), "{warnings}");
    if name == "auto-import-declarations" && config.is_none() {
        for message in ["nuxt prepare", "missing source ../src/gone"] {
            assert_eq!(warnings.matches(message).count(), 1, "{warnings}");
        }
        assert!(warnings.contains("Results may be incomplete"), "{warnings}");
    }
    serde_json::from_slice(&output.stdout).unwrap()
}

const HELPERS: &str = "web/src/helpers.ts";
const BADGE: &str = "web/src/MyBadge.vue";

#[test]
fn generated_names_only_count_where_unbound_and_used() {
    let report = query(&["dead-exports", HELPERS]);
    assert_eq!(report["partial"], true, "{report}");
    assert_eq!(
        report["results"],
        json!([
            {"name":"label","referenced":true,"importerCount":2},
            {"name":"unused","referenced":false,"importerCount":0},
            {"name":"format","referenced":true,"importerCount":1},
            {"name":"UnusedType","referenced":false,"importerCount":0},
            {"name":"other","referenced":true,"importerCount":1}
        ])
    );
    let report = query(&["dead-exports", BADGE]);
    assert_eq!(report["partial"], true, "{report}");
    assert_eq!(
        report["results"],
        json!([{"name":"default","referenced":true,"importerCount":3}])
    );
    let dependents = query(&["dependents", HELPERS]);
    let files = dependents["files"].as_array().unwrap();
    let direct: Vec<_> = files
        .iter()
        .filter(|f| f["depth"] == 1)
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        direct,
        [
            "web/src/MyBadge.vue",
            "web/src/consumer.js",
            "web/src/consumer.ts"
        ],
        "{dependents}"
    );
    let all: Vec<_> = files.iter().map(|f| f["path"].as_str().unwrap()).collect();
    for absent in ["web/src/reassign.ts", "outside.ts"] {
        assert!(!all.contains(&absent), "{dependents}");
    }
}

#[test]
fn vue_tags_and_script_reads_reach_only_the_importing_suite() {
    let report = query(&["dependents", BADGE]);
    let paths: Vec<_> = report["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        paths,
        [
            "web/src/Lazy.vue",
            "web/src/Other.vue",
            "web/src/Page.vue",
            "web/src/page.test.ts"
        ]
    );
    let plan = query(&["tests", "plan", "vitest", "--changed-file", HELPERS]);
    assert_eq!(plan["fallback_triggered"], false);
    assert_eq!(
        plan["selected_tests"].as_array().unwrap().len(),
        1,
        "{plan}"
    );
    assert_eq!(
        plan["selected_tests"][0]["reasons"][0]["path"],
        json!([HELPERS, BADGE, "web/src/Page.vue", "web/src/page.test.ts"])
    );
    let checks = query(&["impacted-checks", HELPERS]);
    assert_eq!(
        checks["checks"][0]["files"],
        json!(["web/src/page.test.ts"]),
        "{checks}"
    );
}

#[test]
fn auto_import_warnings_survive_json_and_check_deduplication() {
    for report in [
        query(&["tests", "plan", "vitest", "--changed-file", HELPERS]),
        query(&["impacted-checks", HELPERS]),
    ] {
        let warnings: Vec<_> = report["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|w| w["type"] == "auto-import-declaration")
            .collect();
        assert_eq!(warnings.len(), 2, "{report}");
        assert_eq!(warnings[0]["file"], "web/.nuxt/imports.d.ts");
        let missing = warnings[0]["message"].as_str().unwrap();
        assert!(missing.contains("nuxt prepare") && missing.contains("may be incomplete"));
        assert_eq!(warnings[1]["file"], "web/generated/imports.d.ts");
        assert!(warnings[1]["message"]
            .as_str()
            .unwrap()
            .contains("missing source ../src/gone"));
    }
}

fn configured_plan(config: &str) -> std::process::Output {
    let fixture = gitignore_fixture::materialize("auto-import-declarations");
    Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .current_dir(fixture.path())
        .args([
            "tests",
            "plan",
            "vitest",
            "--changed-file",
            HELPERS,
            "--config",
            config,
            "--root",
            ".",
            "--format",
            "json",
        ])
        .output()
        .unwrap()
}

#[test]
fn invalid_declaration_warns_only_when_enabled() {
    for (config, count) in [("disabled.yml", 0), ("invalid.yml", 1)] {
        let out = configured_plan(config);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let report: Value = serde_json::from_slice(&out.stdout).unwrap();
        let warnings = report["warnings"].as_array().unwrap();
        assert_eq!(warnings.len(), count, "{report}");
        if count == 1 {
            assert_eq!(warnings[0]["type"], "auto-import-declaration", "{report}");
            assert_eq!(
                warnings[0]["file"], "web/generated/invalid.d.ts",
                "{report}"
            );
        } else {
            assert_eq!(report["selected_tests"], json!([]), "{report}");
        }
    }
}

#[test]
fn outside_project_declaration_is_a_configuration_error() {
    let out = configured_plan("outside.yml");
    let message = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(2), "{message}");
    for part in [
        "projects.web.autoImportDeclarations[0]",
        "../../outside.d.ts",
        "outside --root",
    ] {
        assert!(message.contains(part), "{message}");
    }
    assert!(!message.contains("nuxt prepare"));
}

#[test]
fn vitest_checks_follow_unbound_typescript_calls_with_a_missing_sibling_declaration() {
    let name = "auto-import-consistency";
    let file = "web/src/thing.ts";
    let plan = query_in(name, &["tests", "plan", "vitest", "--changed-file", file]);
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    assert_eq!(
        plan["selected_tests"][0]["reasons"][0]["path"],
        json!([file, "web/src/page.ts", "web/src/page.test.ts"])
    );
    let checks = query_in(name, &["impacted-checks", file]);
    assert_eq!(
        checks["checks"][0]["files"],
        json!(["web/src/page.test.ts"]),
        "{checks}"
    );
    assert_eq!(checks["warnings"][0]["type"], "auto-import-declaration");
    assert_eq!(checks["warnings"][0]["file"], "web/.nuxt/gone.d.ts");
    let dead = query_in(name, &["dead-exports", file]);
    assert_eq!(dead["anyDead"], false, "{dead}");
    assert_eq!(dead["partial"], true, "{dead}");
    assert_eq!(dead["results"][0]["importerCount"], 1);
    let missing = query_config(name, &["dead-exports", file], Some("missing.yml"));
    assert_eq!(missing["anyDead"], true, "{missing}");
    assert_eq!(missing["partial"], true, "{missing}");
    assert_eq!(
        missing["incompleteFiles"][0]["reason"],
        "auto-import-declaration"
    );
    assert_eq!(missing["incompleteFiles"][0]["file"], "web/.nuxt/gone.d.ts");
}

#[test]
fn graph_queries_identify_incomplete_auto_imports() {
    for command in ["dependents", "dependencies", "dead-exports"] {
        let (field, kind) = if command == "dead-exports" {
            ("incompleteFiles", "reason")
        } else {
            ("diagnostics", "kind")
        };
        let report = query(&[command, HELPERS]);
        let gaps = report[field].as_array().unwrap();
        assert_eq!(gaps.len(), 2, "{report}");
        for (gap, file) in gaps
            .iter()
            .zip(["web/.nuxt/imports.d.ts", "web/generated/imports.d.ts"])
        {
            assert_eq!(gap[kind], "auto-import-declaration", "{report}");
            assert_eq!(gap["file"], file, "{report}");
        }
        for (config, expected) in [("invalid.yml", 1), ("disabled.yml", 0)] {
            let report = query_config(
                "auto-import-declarations",
                &[command, HELPERS],
                Some(config),
            );
            assert_eq!(
                report[field].as_array().unwrap().len(),
                expected,
                "{report}"
            );
            if expected == 1 {
                assert_eq!(report[field][0]["file"], "web/generated/invalid.d.ts");
                assert_eq!(report[field][0][kind], "auto-import-declaration");
            }
            if command == "dead-exports" {
                assert_eq!(report["partial"], expected == 1);
            }
        }
    }
}

#[test]
fn inferred_auto_import_scope_respects_both_repository_globs_and_js_substitution() {
    let report = query_in(
        "auto-import-scope",
        &["dependents", "apps/web/src/thing.ts"],
    );
    assert_eq!(
        report["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| &entry["path"])
            .collect::<Vec<_>>(),
        ["apps/web/src/consumer.ts"],
        "{report}"
    );
    assert!(
        !report.to_string().contains("auto-import-declaration"),
        "{report}"
    );
    let dotted = query_in(
        "auto-import-scope",
        &["dependents", "apps/web/src/dotted.ts"],
    );
    assert_eq!(
        dotted["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| &entry["path"])
            .collect::<Vec<_>>(),
        ["apps/web/src/dotted-consumer.ts"],
        "{dotted}"
    );
}

#[test]
fn inferred_auto_import_scope_honors_local_component_aliases() {
    let report = query_in(
        "auto-import-scope",
        &["dependents", "apps/web/src/MyBadge.vue"],
    );
    assert_eq!(
        report["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| &entry["path"])
            .collect::<Vec<_>>(),
        ["apps/web/src/Automatic.vue", "apps/web/src/CamelAuto.vue"],
        "{report}"
    );
    let local = query_in(
        "auto-import-scope",
        &["dependents", "apps/web/src/Local.vue"],
    );
    assert_eq!(
        local["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| &entry["path"])
            .collect::<Vec<_>>(),
        [
            "apps/web/src/CamelLocal.vue",
            "apps/web/src/KebabRegistered.vue",
            "apps/web/src/Registered.vue",
            "apps/web/src/SetupOptions.vue",
            "apps/web/src/Wrapped.vue",
        ],
        "{local}"
    );
}

#[test]
fn visible_declaration_is_skipped_under_explicit_vitest_config_dead_exports() {
    let helpers = query_config(
        "auto-import-declarations",
        &["dead-exports", HELPERS],
        Some("vitest-explicit.yml"),
    );
    assert_eq!(helpers["partial"], true, "{helpers}");
    assert_eq!(
        helpers["results"],
        json!([
            {"name":"label","referenced":true,"importerCount":2},
            {"name":"unused","referenced":false,"importerCount":0},
            {"name":"format","referenced":true,"importerCount":1},
            {"name":"UnusedType","referenced":false,"importerCount":0},
            {"name":"other","referenced":true,"importerCount":1}
        ])
    );
    let badge = query_config(
        "auto-import-declarations",
        &["dead-exports", BADGE],
        Some("vitest-explicit.yml"),
    );
    assert_eq!(badge["partial"], true, "{badge}");
    assert_eq!(
        badge["results"],
        json!([{"name":"default","referenced":true,"importerCount":3}])
    );
}

#[test]
fn missing_inferred_project_root_warns_as_auto_import_declaration_gap() {
    let dead = query_config(
        "auto-import-declarations",
        &["dead-exports", HELPERS],
        Some("missing-root.yml"),
    );
    assert_eq!(dead["partial"], true, "{dead}");
    let gaps = dead["incompleteFiles"].as_array().unwrap();
    assert_eq!(gaps.len(), 1, "{dead}");
    assert_eq!(gaps[0]["reason"], "auto-import-declaration", "{dead}");
    let message = gaps[0]["message"].as_str().unwrap();
    assert!(
        message.contains("Cannot infer root") && message.contains("projects.web.root"),
        "{message}"
    );
    let out = configured_plan("missing-root.yml");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let plan: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        plan["warnings"][0]["type"], "auto-import-declaration",
        "{plan}"
    );
    assert!(
        plan["warnings"][0]["message"]
            .as_str()
            .unwrap()
            .contains("Cannot infer root"),
        "{plan}"
    );
}

#[test]
fn inferred_auto_import_scope_rejects_declarations_beyond_the_repository() {
    let fixture = gitignore_fixture::materialize("auto-import-scope");
    let out = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .current_dir(fixture.path())
        .args([
            "tests",
            "plan",
            "vitest",
            "--changed-file",
            "apps/web/src/thing.ts",
            "--root",
            ".",
            "--config",
            "outside.yml",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    let message = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(2), "{message}");
    assert!(
        message.contains("projects.web.autoImportDeclarations[0]")
            && message.contains("outside --root"),
        "{message}"
    );
}
