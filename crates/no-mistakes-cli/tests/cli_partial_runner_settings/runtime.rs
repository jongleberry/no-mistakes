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
