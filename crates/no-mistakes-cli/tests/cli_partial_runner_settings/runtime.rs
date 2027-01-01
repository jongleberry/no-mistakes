// no-mistakes-disable-file test-correspondence: CLI test exercises the compiled binary
use super::{plan, run_plan};

#[test]
fn runtime_patterns_keep_only_affected_tests() {
    for (case, warning) in [("runtime-include", "include"), ("readable", "")] {
        let tests = plan("vitest", case, "source.js", warning);
        assert_eq!(tests.as_array().unwrap().len(), 3, "{case} {tests}");
        assert_eq!(tests[0]["test_file"], "added/aliased.check.js");
        assert_eq!(tests[1]["test_file"], "added/case.check.js");
        assert_eq!(tests[2]["test_file"], "known/case.test.js");
    }
    let tests = plan(
        "jest",
        "moduleNameMapper-spread",
        "added.js",
        "moduleNameMapper",
    );
    assert_eq!(tests[0]["test_file"], "added/case.test.js");
    assert_eq!(tests[1]["test_file"], "known/case.test.js");
    let tests = plan("jest", "runtime-mapper", "added.js", "moduleNameMapper");
    assert_eq!(tests.as_array().unwrap().len(), 2, "{tests}");
    assert_eq!(tests[0]["test_file"], "affected.test.js");
    assert_eq!(tests[1]["test_file"], "direct.test.js");
    assert_eq!(
        plan("jest", "runtime-mapper", "README.md", "moduleNameMapper"),
        serde_json::json!([])
    );
}

#[test]
fn runtime_patterns_respect_roots_and_excludes() {
    let tests = plan("vitest", "runtime-scope", "source.js", "include");
    assert_eq!(tests.as_array().unwrap().len(), 1, "{tests}");
    assert_eq!(tests[0]["test_file"], "owner/keep.js");
    assert_eq!(tests[0]["targets"][0]["project"], "owner");
}

#[test]
fn runtime_patterns_follow_mapper_keys_and_unresolved_imports() {
    for form in ["imported", "callback", "redirect"] {
        let tests = run_plan(
            "jest",
            "runtime-mapper",
            "added.js",
            "moduleNameMapper",
            Some(form),
        );
        let paths: Vec<_> = tests
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["test_file"].as_str().unwrap())
            .collect();
        if form == "redirect" {
            assert_eq!(paths, ["other.test.js"], "{tests}");
        } else {
            assert_eq!(
                paths,
                ["affected.test.js", "direct.test.js"],
                "{form} {tests}"
            );
        }
        assert!(tests
            .as_array()
            .unwrap()
            .iter()
            .all(|test| test["confidence"] == "low"));
    }
}

#[test]
fn readable_mapper_targets_stay_exact() {
    for form in [
        "join",
        "resolve",
        "template",
        "meta",
        "meta-resolve",
        "cwd",
        "cwd-resolve",
        "direct",
        "spread",
        "esm",
        "react",
        "workspace",
    ] {
        for change in [
            "src/m1.js",
            "src/orphan.js",
            "README.md",
            "package.json",
            "packages/local/index.js",
            "src/virtual.js",
        ] {
            let tests = run_plan("jest", "readable-mappers", change, "", Some(form));
            let paths = tests
                .as_array()
                .unwrap()
                .iter()
                .map(|test| test["test_file"].as_str().unwrap())
                .collect::<Vec<_>>();
            let expected = match (form, change) {
                ("direct" | "spread" | "esm", "src/virtual.js") => vec!["virtual.test.js"],
                ("workspace", "packages/local/index.js") => vec!["workspace.test.js"],
                (_, "src/m1.js") => vec!["m1.test.js"],
                _ => vec![],
            };
            assert_eq!(paths, expected, "{form} {change} {tests}");
            assert!(
                tests
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|test| test["confidence"] == "high"),
                "{form} {change} {tests}"
            );
        }
    }
}

#[test]
fn unread_mapper_skips_declared_packages_builtins_and_metadata() {
    for (case, form) in [
        ("readable-mappers", Some("unknown")),
        ("runtime-mapper", None),
    ] {
        for file in ["README.md", "package.json"] {
            assert_eq!(
                run_plan("jest", case, file, "moduleNameMapper", form),
                serde_json::json!([]),
                "{case} {file}"
            );
        }
    }
    let tests = run_plan(
        "jest",
        "readable-mappers",
        "src/orphan.js",
        "moduleNameMapper",
        Some("unknown"),
    );
    assert_eq!(tests.as_array().unwrap().len(), 2, "{tests}");
    assert_eq!(tests[0]["test_file"], "virtual.test.js");
    assert_eq!(tests[1]["test_file"], "workspace.test.js");
}

#[test]
fn mapper_overrides_replace_earlier_entries_and_keep_key_position() {
    for (form, new_file, old_file, expected, warning) in [
        (
            "helper",
            "src/new.js",
            "src/old.js",
            "helper.test.js",
            "moduleNameMapper",
        ),
        (
            "paths",
            "src/new/mod.js",
            "src/old/mod.js",
            "paths.test.js",
            "",
        ),
    ] {
        let tests = run_plan("jest", "mapper-override", new_file, warning, Some(form));
        let paths: Vec<_> = tests
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["test_file"].as_str().unwrap())
            .collect();
        assert_eq!(paths, [expected], "{form} {new_file} {tests}");
        let old_tests = run_plan("jest", "mapper-override", old_file, warning, Some(form));
        assert_eq!(
            old_tests,
            serde_json::json!([]),
            "{form} {old_file} {old_tests}"
        );
    }
}

#[test]
fn paths_to_module_name_mapper_warns_when_use_esm_is_enabled() {
    let tests = run_plan(
        "jest",
        "mapper-override",
        "src/new/mod.js",
        "moduleNameMapper",
        Some("use-esm"),
    );
    let paths: Vec<_> = tests
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(
        paths,
        ["dual.test.js", "helper.test.js", "paths.test.js"],
        "{tests}"
    );
}

#[test]
fn require_resolve_mapper_uses_require_export_condition() {
    let cjs_tests = run_plan(
        "jest",
        "mapper-override",
        "packages/dual-lib/cjs.js",
        "",
        Some("dual"),
    );
    let cjs_paths: Vec<_> = cjs_tests
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(cjs_paths, ["dual.test.js"], "{cjs_tests}");
    let esm_tests = run_plan(
        "jest",
        "mapper-override",
        "packages/dual-lib/esm.js",
        "",
        Some("dual"),
    );
    assert_eq!(esm_tests, serde_json::json!([]), "{esm_tests}");
}

#[test]
fn runtime_include_survives_extends_and_named_projects() {
    for case in ["runtime-extends", "runtime-named"] {
        let tests = plan("vitest", case, "source.js", "include");
        let paths: Vec<_> = tests
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["test_file"].as_str().unwrap())
            .collect();
        assert_eq!(
            paths,
            ["added/case.check.js", "known/case.test.js"],
            "{case} {tests}"
        );
    }
}

#[test]
fn const_bound_non_string_include_remains_a_config_error() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/partial-vitest-runtime-include");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "tests",
            "plan",
            "vitest",
            "--root",
            root.to_str().unwrap(),
            "--config",
            "invalid-const.yml",
            "--changed-file",
            "source.js",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(!output.status.success(), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stderr.contains("expected string literal array entries for include")
            || stdout.contains("expected string literal array entries for include"),
        "stdout={stdout}\nstderr={stderr}"
    );
}
