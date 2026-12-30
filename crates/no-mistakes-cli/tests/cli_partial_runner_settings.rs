// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use serde_json::Value;
use std::path::Path;
use std::process::Command;

fn plan(runner: &str, case: &str, changed: &str, setting: &str) -> Value {
    run_plan(runner, case, changed, setting, None)
}

fn run_plan(runner: &str, case: &str, changed: &str, setting: &str, form: Option<&str>) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(format!("partial-{runner}-{case}"));
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["tests", "plan", runner, "--root"])
        .arg(root)
        .args(
            form.into_iter()
                .flat_map(|name| ["--config".to_owned(), format!("{name}.yml")]),
        )
        .args([
            "--changed-file",
            changed,
            "--full-suite-threshold",
            "off",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: Value = serde_json::from_slice(&output.stdout).unwrap();
    let config = if let Some(name) = form {
        let extension = if runner == "jest" { "cjs" } else { "mjs" };
        format!("{runner}.{name}.config.{extension}")
    } else if case.starts_with("workspace") {
        "vitest.workspace.mjs".to_owned()
    } else {
        format!("{runner}.config.mjs")
    };
    if setting.is_empty() {
        let warnings = plan["warnings"].as_array().unwrap();
        assert!(warnings.iter().all(|warning| {
            changed == "package.json" && warning["type"] == "package-manifest-no-baseline"
        }), "{plan}");
        return plan["selected_tests"].clone();
    }
    assert!(
        plan["warnings"].as_array().unwrap().iter().any(|warning| {
            warning["file"] == config && warning["message"].as_str().unwrap().contains(setting)
        }),
        "{case} {plan}"
    );
    plan["selected_tests"].clone()
}

#[test]
fn jest_keeps_the_child_target_and_plans_the_dynamic_sibling() {
    let tests = plan("jest", "projects", "source.js", "projects");
    assert_eq!(tests[0]["test_file"], "added/case.test.js");
    assert_eq!(tests[0]["targets"][0]["config"], "jest.config.mjs");
    assert_eq!(tests[1]["test_file"], "known/case.custom.js");
    assert_eq!(tests[1]["targets"][0]["config"], "known/jest.config.cjs");
}

#[test]
fn imported_setup_changes_only_select_the_owning_project() {
    for case in ["setupFiles-import", "setupFiles-barrel", "setupFiles-star"] {
        let tests = plan("vitest", case, "added.js", "setupFiles");
        assert_eq!(tests.as_array().unwrap().len(), 1);
        assert_eq!(tests[0]["test_file"], "known/case.test.js");
        assert_eq!(tests[0]["targets"][0]["project"], "one");
        assert_eq!(
            plan("vitest", case, "orphan.js", "setupFiles"),
            serde_json::json!([])
        );
    }
}

#[test]
fn partial_settings_keep_readable_tests_and_cover_unread_entries() {
    for (runner, case, change, setting) in [
        ("vitest", "include-barrel", "source.js", "include"),
        ("vitest", "include-import", "source.js", "include"),
        ("vitest", "include-callback", "source.js", "include"),
        ("vitest", "workspace-import", "source.js", "projects"),
        ("vitest", "projects-barrel", "source.js", "projects"),
        ("vitest", "projects-package", "source.js", "projects"),
        ("jest", "setupFiles-callback", "added.js", "setupFiles"),
    ] {
        let tests = plan(runner, case, change, setting);
        let added = if setting == "include" {
            "added/case.check.js"
        } else {
            "added/case.test.js"
        };
        assert_eq!(tests[0]["test_file"], added, "{case} {tests}");
        assert_eq!(
            tests[1]["test_file"], "known/case.test.js",
            "{case} {tests}"
        );
    }
}

#[test]
fn workspace_reports_the_partial_include_only_on_its_child_config() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/vitest-config-owners");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["tests", "plan", "vitest", "--root"])
        .arg(root)
        .args([
            "--config",
            "forms/workspace-json.yml",
            "--changed-file",
            "packages/ui/src/label.ts",
            "--full-suite-threshold",
            "off",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: Value = serde_json::from_slice(&output.stdout).unwrap();
    let warnings = plan["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{plan}");
    assert_eq!(warnings[0]["file"], "packages/ui/vitest.config.ts");
    assert!(warnings[0]["message"].as_str().unwrap().contains("include"));
}

#[test]
fn ts_jest_mapper_preserves_resolved_alias_selection() {
    for form in ["direct", "spread"] {
        for changed in ["src/m1.ts", "src/orphan.ts", "README.md", "docs/guide.md"] {
            let tests = run_plan("jest", "ts-jest", changed, "", Some(form));
            let actual: Vec<_> = tests
                .as_array()
                .unwrap()
                .iter()
                .map(|t| t["test_file"].as_str().unwrap())
                .collect();
            let expected = if changed == "src/m1.ts" {
                vec!["src/m1.test.ts"]
            } else {
                vec![]
            };
            assert_eq!(actual, expected, "{form} {changed}");
        }
    }
}

#[test]
fn partial_configs_do_not_widen_unrelated_changes() {
    for (runner, case, setting) in [
        ("jest", "moduleNameMapper-spread", "moduleNameMapper"),
        ("jest", "setupFiles-callback", "setupFiles"),
        ("vitest", "setupFiles-import", "setupFiles"),
    ] {
        for file in ["README.md", "orphan.js"] {
            let tests = plan(runner, case, file, setting);
            assert_eq!(tests, serde_json::json!([]), "{case} {file}");
        }
    }
}

#[test]
fn jest_callback_lists_keep_their_literals_and_skip_unrelated_files() {
    for (setting, changed) in [
        ("testMatch", "source.js"),
        ("testRegex", "source.js"),
        ("globalSetup", "added.js"),
        ("setupFilesAfterEnv", "added.js"),
    ] {
        let selected = |file| run_plan("jest", "setupFiles-callback", file, setting, Some(setting));
        let tests = selected(changed);
        assert_eq!(
            tests[0]["test_file"], "added/case.test.js",
            "{setting} {tests}"
        );
        assert_eq!(
            tests[1]["test_file"], "known/case.test.js",
            "{setting} {tests}"
        );
        for file in ["README.md", "orphan.js"] {
            assert_eq!(selected(file), serde_json::json!([]), "{setting} {file}");
        }
    }
}

#[test]
fn jest_callback_writes_keep_default_matches_and_warn() {
    for (form, key, change) in [
        ("holder", "testMatch", "source.js"),
        ("holderSpread", "testMatch", "source.js"),
        ("holderAssign", "testRegex", "source.js"),
        ("holderIgnore", "testPathIgnorePatterns", "source.js"),
        ("holderAlias", "roots", "source.js"),
        ("holderSetup", "setupFiles", "added.js"),
        ("holderAfter", "setupFilesAfterEnv", "added.js"),
        ("holderGlobal", "globalSetup", "added.js"),
        ("module", "testMatch", "source.js"),
        ("initializer", "testMatch", "source.js"),
        ("alias", "testMatch", "source.js"),
        ("roots", "roots", "source.js"),
        ("setup", "setupFilesAfterEnv", "added.js"),
    ] {
        let tests = run_plan("jest", "setupFiles-callback", change, key, Some(form));
        assert_eq!(tests[0]["test_file"], "added/case.test.js", "{form}");
        assert_eq!(tests[1]["test_file"], "known/case.test.js", "{form}");
    }
}

#[test]
fn jest_project_writes_keep_the_known_project_and_cover_the_added_one() {
    for form in ["projects", "holderProjects"] {
        let tests = run_plan("jest", "projects", "source.js", "projects", Some(form));
        assert_eq!(tests[0]["test_file"], "added/case.test.js");
        assert_eq!(tests[1]["test_file"], "known/case.custom.js");
    }
}

#[test]
fn vitest_callback_writes_through_the_config_keep_default_matches() {
    for form in ["direct", "spread", "helper", "root", "loop"] {
        let tests = run_plan("vitest", "holder", "source.js", "Vitest", Some(form));
        assert_eq!(tests[0]["test_file"], "added/case.test.js");
        assert_eq!(tests[1]["test_file"], "known/case.test.js");
    }
}

#[test]
fn jest_callback_prefixes_cannot_silently_narrow_any_setting() {
    // Both default tests remain candidates when a callback can change its settings.
    for setting in [
        "testMatch",
        "testRegex",
        "testPathIgnorePatterns",
        "roots",
        "rootDir",
        "projects",
        "setupFiles",
        "setupFilesAfterEnv",
        "globalSetup",
        "globalTeardown",
        "moduleNameMapper",
        "displayName",
        "testTimeout",
    ] {
        for write in ["direct", "alias", "argument", "helper", "root", "loop"] {
            let form = format!("{write}-{setting}");
            let tests = run_plan("jest", "callback-matrix", "source.js", setting, Some(&form));
            let files: Vec<_> = tests
                .as_array()
                .unwrap()
                .iter()
                .map(|test| test["test_file"].as_str().unwrap())
                .collect();
            assert_eq!(
                files,
                ["added/case.test.js", "known/case.test.js"],
                "{form}"
            );
        }
    }
}

#[test]
fn literal_callback_declarations_keep_the_configured_scope() {
    for (runner, case) in [("jest", "callback-matrix"), ("vitest", "holder")] {
        let notice = if runner == "jest" { "fewer tests" } else { "" };
        let tests = run_plan(runner, case, "source.js", notice, Some("literal"));
        assert_eq!(tests.as_array().unwrap().len(), 1, "{runner} {tests}");
        assert_eq!(tests[0]["test_file"], "known/case.test.js");
    }
}

#[test]
fn callback_reachability_keeps_literal_settings_and_bounds_setup_changes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/partial-callback-reachability");
    let cases: Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("cases.json")).unwrap()).unwrap();
    for case in cases.as_array().unwrap() {
        let runner = case["runner"].as_str().unwrap();
        let config = format!("{}.yml", case["name"].as_str().unwrap());
        for changed in ["source.js", "test/setup.ts", "README.md"] {
            let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
                .args(["tests", "plan", runner, "--root"])
                .arg(&root)
                .args([
                    "--config",
                    &config,
                    "--changed-file",
                    changed,
                    "--full-suite-threshold",
                    "off",
                    "--json",
                ])
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{config}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let plan: Value = serde_json::from_slice(&output.stdout).unwrap();
            let files = plan["selected_tests"]
                .as_array()
                .unwrap()
                .iter()
                .map(|test| test["test_file"].as_str().unwrap())
                .collect::<Vec<_>>();
            let expected: &[&str] = match case[changed].as_str().unwrap() {
                "known" => &["known/a.test.js"],
                "both" => &["extra/b.test.js", "known/a.test.js"],
                "none" => &[],
                value => panic!("Invalid selection {value}"),
            };
            assert_eq!(files, expected, "{config} {changed}: {plan}");
            let warnings = plan["warnings"].as_array().unwrap();
            if config == "escape.yml" && changed == "source.js" {
                assert!(warnings.iter().any(|w| w["message"].as_str().unwrap().contains("setupFiles")), "{plan}");
            }
            if case["warning"].is_null() {
                assert!(warnings.is_empty(), "{config}: {plan}");
            } else if changed == "source.js" {
                assert!(
                    warnings.iter().any(|w| w["type"] == case["warning"]),
                    "{config}: {plan}"
                );
            }
        }
    }
}

#[test]
fn callback_invocations_follow_settings_and_ignore_unrelated_work() {
    for (runner, case, warning, notice) in [
        ("jest", "callback-matrix", "testMatch", "fewer tests"),
        ("vitest", "holder", "Vitest", ""),
    ] {
        for form in [
            "inline",
            "declaration",
            "arrow",
            "expression",
            "iife",
            "passed",
        ] {
            for write in ["direct", "alias"] {
                let name = format!("invoke-{form}-{write}");
                let tests = run_plan(runner, case, "source.js", warning, Some(&name));
                assert_eq!(
                    tests[0]["test_file"], "added/case.test.js",
                    "{runner} {name}"
                );
                assert_eq!(
                    tests[1]["test_file"], "known/case.test.js",
                    "{runner} {name}"
                );
            }
        }
        for form in [
            "eval",
            "destructure",
            "rename",
            "nested",
            "default",
            "array",
            "static",
            "instance",
            "late",
            "method",
        ] {
            let name = format!("invoke-{form}");
            let tests = run_plan(runner, case, "source.js", warning, Some(&name));
            assert_eq!(
                tests[0]["test_file"], "added/case.test.js",
                "{runner} {name}"
            );
            assert_eq!(
                tests[1]["test_file"], "known/case.test.js",
                "{runner} {name}"
            );
        }
        for form in [
            "env", "log", "plugin", "ci", "constant", "path", "preset", "process",
        ] {
            let name = format!("ordinary-{form}");
            let tests = run_plan(runner, case, "source.js", notice, Some(&name));
            assert_eq!(tests.as_array().unwrap().len(), 1, "{runner} {name}");
            assert_eq!(
                tests[0]["test_file"], "known/case.test.js",
                "{runner} {name}"
            );
        }
    }
}

#[test]
fn setup_writes_select_the_owning_tests() {
    for runner in ["vitest", "jest"] {
        for key in ["setupFiles", "globalSetup"] {
            for write in [
                "push", "unshift", "splice", "index", "length", "helper", "alias",
            ] {
                let form = format!("{key}-{write}");
                let tests = setup_write_plan(runner, &form, "b.js");
                assert_eq!(
                    tests[0]["test_file"], "case.test.js",
                    "{runner} {form} {tests}"
                );
            }
        }
    }
    for (runner, form) in [
        ("jest", "module"),
        ("vitest", "inline"),
        ("vitest", "helper"),
        ("vitest", "imported"),
    ] {
        let tests = setup_write_plan(runner, form, "b.js");
        assert_eq!(
            tests[0]["test_file"], "case.test.js",
            "{runner} {form} {tests}"
        );
    }
    for file in ["data.json", "data.custom"] {
        assert_eq!(
            setup_write_plan("jest", "extensions", file)[0]["test_file"],
            "case.test.js"
        );
    }
    assert_eq!(
        setup_write_plan("jest", "extensions", "README.md"),
        serde_json::json!([])
    );
}

fn setup_write_plan(runner: &str, form: &str, changed: &str) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(format!("partial-{runner}-setup-writes"));
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["tests", "plan", runner, "--root"])
        .arg(root)
        .args([
            "--config",
            &format!("{form}.yml"),
            "--changed-file",
            changed,
            "--full-suite-threshold",
            "off",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{runner} {form} {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: Value = serde_json::from_slice(&output.stdout).unwrap();
    plan["selected_tests"].clone()
}

#[path = "cli_partial_runner_settings/runtime.rs"]
mod runtime;

#[path = "cli_partial_runner_settings/setup_reads.rs"]
mod setup_reads;
