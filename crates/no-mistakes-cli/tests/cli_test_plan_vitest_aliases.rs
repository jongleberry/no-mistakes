// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use serde_json::{json, Value};
use std::path::Path;
use std::process::{Command, Output};

fn fixture_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/vitest-resolve-alias")
}

fn run_cli(config: &str, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .args(["--root"])
        .arg(fixture_root())
        .args(["--config", config, "--format", "json"])
        .output()
        .unwrap()
}

fn plan(form: &str, changed: &[&str]) -> Value {
    let mut args = vec!["tests", "plan", "vitest", "--full-suite-threshold", "off"];
    for file in changed {
        args.extend(["--changed-file", file]);
    }
    let output = run_cli(&format!("{form}.yml"), &args);
    assert!(
        output.status.success(),
        "{form} {changed:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn selected(report: &Value) -> Vec<&str> {
    report["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["test_file"].as_str().unwrap())
        .collect()
}

fn assert_alias_warning_file(report: &Value, file: &str, line: u64, field: &str, count: usize) {
    let noun = if count == 1 { "entry" } else { "entries" };
    let expected = format!("Cannot resolve {count} Vitest `{field}` {noun} statically.");
    let warnings = report["warnings"].as_array().unwrap();
    let matched = warnings.iter().any(|w| {
        w["type"] == "test-config-fallback"
            && w["file"] == file
            && w["line"] == line
            && w["message"].as_str().is_some_and(|msg| {
                msg.contains(&expected) && msg.contains("fileURLToPath(new URL(...))")
            })
    });
    assert!(
        matched,
        "expected warning at {file}:{line} ({expected}): {report}"
    );
}

fn assert_alias_warning(report: &Value, form: &str, line: u64) {
    let config = format!("vitest.{form}.config.ts");
    assert_alias_warning_file(report, &config, line, "resolve.alias", 1);
}

#[test]
fn readable_vitest_alias_forms_narrow_without_warnings() {
    for form in [
        "array-readable",
        "spread-array",
        "spread-object",
        "test-alias-array",
        "imported",
        "imported-spread",
    ] {
        for (changed, expected) in [
            ("mocks/card-stub.tsx", vec!["aliased/card.test.ts"]),
            ("mocks/banner-stub.tsx", vec!["aliased/banner.test.ts"]),
            ("mocks/lib/helper.ts", vec!["aliased/banner.test.ts"]),
            ("src/other.ts", vec!["aliased/other.test.ts"]),
            ("src/math.ts", vec!["unit/math.test.ts"]),
            ("README.md", vec![]),
        ] {
            let report = plan(form, &[changed]);
            assert_eq!(report["warnings"], json!([]), "{form} {changed}: {report}");
            assert_eq!(
                report["fallback_triggered"], false,
                "{form} {changed}: {report}"
            );
            assert_eq!(selected(&report), expected, "{form} {changed}: {report}");
        }
    }
}

#[test]
fn unreadable_vitest_alias_forms_warn_and_scope_fallback_to_owning_project() {
    let all_aliased = vec![
        "aliased/banner.test.ts",
        "aliased/card.test.ts",
        "aliased/other.test.ts",
    ];
    for (form, line) in [
        ("spread-map", 12),
        ("call", 13),
        ("regex-find", 10),
        ("custom-resolver", 10),
        ("mutated-spread", 14),
    ] {
        let mock = plan(form, &["mocks/card-stub.tsx"]);
        assert_alias_warning(&mock, form, line);
        assert_eq!(mock["fallback_triggered"], true, "{form}: {mock}");
        assert_eq!(selected(&mock), all_aliased, "{form}: {mock}");
        for test in mock["selected_tests"].as_array().unwrap() {
            for target in test["targets"].as_array().unwrap() {
                assert_eq!(target["project"], "aliased", "{form}: {mock}");
            }
        }

        let normal_aliased = plan(form, &["src/other.ts"]);
        assert_alias_warning(&normal_aliased, form, line);
        assert_eq!(
            normal_aliased["fallback_triggered"], false,
            "{form}: {normal_aliased}"
        );
        assert_eq!(
            selected(&normal_aliased),
            vec!["aliased/other.test.ts"],
            "{form}: {normal_aliased}"
        );

        let other_project = plan(form, &["src/math.ts"]);
        assert_alias_warning(&other_project, form, line);
        assert_eq!(
            other_project["fallback_triggered"], false,
            "{form}: {other_project}"
        );
        assert_eq!(
            selected(&other_project),
            vec!["unit/math.test.ts"],
            "{form}: {other_project}"
        );

        let docs = plan(form, &["README.md"]);
        assert_alias_warning(&docs, form, line);
        assert_eq!(docs["fallback_triggered"], false, "{form}: {docs}");
        assert_eq!(selected(&docs), Vec::<&str>::new(), "{form}: {docs}");

        let e2e = plan(form, &["e2e/checkout.spec.ts"]);
        assert_alias_warning(&e2e, form, line);
        assert_eq!(e2e["fallback_triggered"], false, "{form}: {e2e}");
        assert_eq!(selected(&e2e), Vec::<&str>::new(), "{form}: {e2e}");

        let mixed = plan(form, &["src/math.ts", "mocks/card-stub.tsx"]);
        assert_alias_warning(&mixed, form, line);
        assert_eq!(mixed["fallback_triggered"], true, "{form}: {mixed}");
        let entries = mixed["selected_tests"].as_array().unwrap();
        assert_eq!(entries.len(), 4, "{form}: {mixed}");
        let unit = entries
            .iter()
            .find(|e| e["test_file"] == "unit/math.test.ts")
            .unwrap();
        assert_eq!(unit["confidence"], "high", "{form}: {mixed}");
        for entry in entries
            .iter()
            .filter(|e| e["test_file"] != "unit/math.test.ts")
        {
            assert_eq!(entry["confidence"], "low", "{form}: {mixed}");
        }
    }
}

#[test]
fn unreadable_vitest_alias_fallback_covers_vite_assets() {
    let report = plan("asset-alias", &["mocks/geometry.wasm"]);

    assert_alias_warning(&report, "asset-alias", 13);
    assert_eq!(report["fallback_triggered"], true, "{report}");
    assert_eq!(
        report["fallback_reason"], "Vitest aliases could not be read statically; selected owning project tests",
        "{report}"
    );
    assert_eq!(selected(&report), vec!["assets/geometry.test.ts"], "{report}");

    let geometry = report["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|test| test["test_file"] == "assets/geometry.test.ts")
        .unwrap();
    assert!(
        geometry["reasons"].as_array().unwrap().iter().any(|reason| {
            reason["changed_file"] == "mocks/geometry.wasm"
                && reason["via"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|via| via == "possible-vitest-alias")
        }),
        "expected the wasm asset to produce a possible-vitest-alias reason: {geometry}"
    );

    let markdown = plan("asset-alias", &["README.md"]);
    assert_alias_warning(&markdown, "asset-alias", 13);
    assert_eq!(markdown["fallback_triggered"], false, "{markdown}");
    assert_eq!(selected(&markdown), Vec::<&str>::new(), "{markdown}");
}

#[test]
fn partial_array_keeps_readable_sibling_narrow_and_warns_for_regex_entry() {
    let readable = plan("partial-array", &["mocks/banner-stub.tsx"]);
    assert_alias_warning(&readable, "partial-array", 18);
    assert_eq!(readable["fallback_triggered"], false, "{readable}");
    assert_eq!(selected(&readable), vec!["aliased/banner.test.ts"]);

    let unreadable = plan("partial-array", &["mocks/card-stub.tsx"]);
    assert_alias_warning(&unreadable, "partial-array", 18);
    assert_eq!(unreadable["fallback_triggered"], true, "{unreadable}");
    assert_eq!(
        selected(&unreadable),
        vec![
            "aliased/banner.test.ts",
            "aliased/card.test.ts",
            "aliased/other.test.ts",
        ]
    );
}

#[test]
fn strict_unresolved_config_fails_only_for_unreadable_alias() {
    let unreadable = run_cli(
        "strict.yml",
        &[
            "tests",
            "plan",
            "vitest",
            "--changed-file",
            "mocks/card-stub.tsx",
        ],
    );
    assert_eq!(unreadable.status.code(), Some(2), "{unreadable:?}");
    let stderr = String::from_utf8_lossy(&unreadable.stderr);
    assert!(stderr.contains("vitest.call.config.ts:13"), "{stderr}");

    let readable = run_cli(
        "array-readable.yml",
        &[
            "tests",
            "plan",
            "vitest",
            "--unresolved-config",
            "error",
            "--changed-file",
            "mocks/card-stub.tsx",
        ],
    );
    assert!(
        readable.status.success(),
        "{}",
        String::from_utf8_lossy(&readable.stderr)
    );
}

#[test]
fn impacted_checks_reflects_readable_and_unreadable_vitest_aliases() {
    let readable_out = run_cli(
        "array-readable.yml",
        &["impacted-checks", "mocks/card-stub.tsx"],
    );
    assert!(readable_out.status.success(), "{readable_out:?}");
    let readable: Value = serde_json::from_slice(&readable_out.stdout).unwrap();
    assert_eq!(readable["warnings"], json!([]), "{readable}");
    assert_eq!(readable["fallback_triggered"], false, "{readable}");
    assert_eq!(
        readable["checks"][0]["files"],
        json!(["aliased/card.test.ts"]),
        "{readable}"
    );

    let call_out = run_cli("call.yml", &["impacted-checks", "mocks/card-stub.tsx"]);
    assert!(call_out.status.success(), "{call_out:?}");
    let call: Value = serde_json::from_slice(&call_out.stdout).unwrap();
    assert_alias_warning(&call, "call", 13);
    assert_eq!(call["fallback_triggered"], true, "{call}");
    assert_eq!(
        call["checks"][0]["files"],
        json!([
            "aliased/banner.test.ts",
            "aliased/card.test.ts",
            "aliased/other.test.ts"
        ]),
        "{call}"
    );
}

#[test]
fn resolve_object_spread_method_and_non_object_forms_warn_accurately() {
    for (form, expected_fields) in [
        ("resolve-nested", vec!["resolve", "resolve.alias"]),
        ("resolve-value-forms", vec!["resolve"]),
        ("resolve-object-entries", vec!["resolve.alias"]),
    ] {
        let report = plan(form, &["src/math.ts"]);
        assert_eq!(
            selected(&report),
            vec!["unit/math.test.ts"],
            "{form}: {report}"
        );
        assert_eq!(report["fallback_triggered"], false, "{form}: {report}");
        let warnings = report["warnings"].as_array().unwrap();
        assert!(!warnings.is_empty(), "{form}: {report}");
        for field in expected_fields {
            assert!(
                warnings.iter().any(|w| {
                    w["type"] == "test-config-fallback"
                        && w["message"]
                            .as_str()
                            .is_some_and(|msg| msg.contains(&format!("`{field}`")))
                }),
                "{form} missing warning for `{field}`: {report}"
            );
        }
    }
}

#[test]
fn cwd_root_and_object_entries_map_resolve_and_preserve_order() {
    for (changed, expected) in [
        ("web/card.ts", vec!["ordered/card.test.ts"]),
        ("web/widget.ts", vec!["ordered/widget.test.ts"]),
        ("src/other.ts", vec!["ordered/other.test.ts"]),
        ("mocks/card-stub.tsx", vec![]),
    ] {
        let report = plan("cwd-root", &[changed]);
        assert_eq!(
            report["warnings"],
            json!([]),
            "cwd-root {changed}: {report}"
        );
        assert_eq!(
            report["fallback_triggered"], false,
            "cwd-root {changed}: {report}"
        );
        assert_eq!(selected(&report), expected, "cwd-root {changed}: {report}");
    }
    for (changed, expected) in [
        ("mocks/card-stub.tsx", vec!["ordered/card.test.ts"]),
        ("web/card.ts", vec![]),
        ("web/widget.ts", vec!["ordered/widget.test.ts"]),
        ("src/other.ts", vec!["ordered/other.test.ts"]),
    ] {
        let report = plan("entries-map-order", &[changed]);
        assert_eq!(
            report["warnings"],
            json!([]),
            "entries-map-order {changed}: {report}"
        );
        assert_eq!(
            report["fallback_triggered"], false,
            "entries-map-order {changed}: {report}"
        );
        assert_eq!(
            selected(&report),
            expected,
            "entries-map-order {changed}: {report}"
        );
    }
}

#[test]
fn cwd_non_root_unknown_env_and_imported_mutation_stay_unread() {
    let diff_dir = plan("cwd-different-dir", &["web/widget.ts"]);
    assert_alias_warning_file(&diff_dir, "shared-web-alias.ts", 4, "resolve.alias", 1);
    assert_alias_warning_file(
        &diff_dir,
        "vitest.cwd-diff.config.ts",
        12,
        "resolve.alias",
        1,
    );
    assert_eq!(diff_dir["fallback_triggered"], true, "{diff_dir}");

    let unknown_dir = plan("cwd-unknown-dir", &["web/widget.ts"]);
    assert_alias_warning_file(
        &unknown_dir,
        "sub/vitest.cwd-unknown.config.ts",
        10,
        "resolve.alias",
        1,
    );
    assert_eq!(unknown_dir["fallback_triggered"], true, "{unknown_dir}");

    let env_report = plan("env-value", &["mocks/card-stub.tsx"]);
    assert_alias_warning_file(
        &env_report,
        "vitest.env-value.config.ts",
        10,
        "resolve.alias",
        2,
    );
    assert_eq!(env_report["fallback_triggered"], true, "{env_report}");

    let mutated = plan("imported-mutated", &["mocks/card-stub.tsx"]);
    assert_alias_warning_file(&mutated, "shared-mutated-aliases.ts", 3, "resolve.alias", 1);
    assert_eq!(mutated["fallback_triggered"], true, "{mutated}");
}

#[test]
fn grouped_warnings_report_first_line_and_count_without_double_counting() {
    let readable = plan("grouped-warnings", &["mocks/banner-stub.tsx"]);
    assert_eq!(
        readable["warnings"].as_array().unwrap().len(),
        2,
        "{readable}"
    );
    assert_alias_warning_file(&readable, "shared-unread-aliases.ts", 8, "resolve.alias", 4);
    assert_alias_warning_file(
        &readable,
        "vitest.grouped-warnings.config.ts",
        14,
        "resolve.alias",
        3,
    );
    assert_eq!(readable["fallback_triggered"], false, "{readable}");
    assert_eq!(
        selected(&readable),
        vec!["aliased/banner.test.ts"],
        "{readable}"
    );
}

#[test]
fn member_namespace_require_barrel_and_function_entry_forms_work() {
    let report = plan("alias-coverage", &["web/widget.ts"]);
    let tests = selected(&report);
    assert!(tests.contains(&"ordered/widget.test.ts"), "{report}");
    let projects: Vec<_> = report["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["test_file"] == "ordered/widget.test.ts")
        .unwrap()["targets"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["project"].as_str())
        .collect();
    for expected in ["ns", "member", "req", "barrel", "star", "fn-entries"] {
        assert!(
            projects.contains(&expected),
            "missing {expected}: {projects:?}"
        );
    }
    let warnings = report["warnings"].as_array().unwrap();
    for file in [
        "vitest.alias-coverage.config.ts",
        "shared-bundle.ts",
        "shared-reassigned.ts",
    ] {
        assert!(
            warnings
                .iter()
                .any(|w| w["type"] == "test-config-fallback" && w["file"] == file),
            "missing warning for {file}: {report}"
        );
    }
}

#[test]
fn imported_map_writes_warn_for_spreads_and_entries() {
    for mutation in ["assign", "delete", "write"] {
        for (kind, line) in [("spread", 3), ("entries", 4)] {
            let report = plan(&format!("{mutation}-{kind}"), &["mocks/card-stub.tsx"]);
            assert_alias_warning_file(&report, &format!("{mutation}.ts"), line, "resolve.alias", 1);
            assert_eq!(report["fallback_triggered"], true, "{report}");
            assert_eq!(
                selected(&report),
                vec![
                    "aliased/banner.test.ts",
                    "aliased/card.test.ts",
                    "aliased/other.test.ts"
                ]
            );
        }
    }
}

#[test]
fn test_accessor_warns_for_hidden_aliases() {
    let report = plan("accessor", &["mocks/card-stub.tsx"]);
    assert_alias_warning_file(&report, "vitest.accessor.config.ts", 2, "test.alias", 1);
}
