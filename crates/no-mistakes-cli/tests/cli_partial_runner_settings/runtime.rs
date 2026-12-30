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
