use super::*;

#[test]
fn check_applies_patch_coverage_to_the_same_saved_diff() {
    use no_mistakes::test_support::{git_commit_all, git_init, materialize_saved_fixture};

    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/coverage-patch/fixture");
    let repository = materialize_saved_fixture(&fixtures.join("base"));
    let root = repository.path();
    git_init(root);
    git_commit_all(root, "base");
    std::fs::copy(fixtures.join("patch/src/main.ts"), root.join("src/main.ts")).unwrap();
    let options = json!({ "root": root, "config": root.join("strict.yml") });
    let result: serde_json::Value = serde_json::from_str(
        &check_json_impl(crate::options::test_json_arg(options.to_string())).unwrap(),
    )
    .unwrap();
    let rules = result["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0]["rule"], "coverage-patch");
    assert_eq!(rules[0]["file"], "src/main.ts");
    assert_eq!(rules[0]["line"], 3);
}

#[test]
fn check_and_analyze_project_keep_unchanged_files_out_of_coverage_patch_scope() {
    use no_mistakes::test_support::{git_commit_all, git_init, materialize_saved_fixture};

    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/coverage-patch/fixture/unchanged-scope");
    let repository = materialize_saved_fixture(&fixtures.join("base"));
    let root = repository.path();
    git_init(root);
    git_commit_all(root, "base");
    std::fs::copy(
        fixtures.join("patch/src/changed.ts"),
        root.join("src/changed.ts"),
    )
    .unwrap();

    let check_options = json!({ "root": root, "config": root.join("config.yml") });
    let check_report: serde_json::Value = serde_json::from_str(
        &check_json_impl(crate::options::test_json_arg(check_options.to_string())).unwrap(),
    )
    .unwrap();
    let project_options = json!({
        "root": root,
        "config": root.join("config.yml"),
        "reports": [{ "type": "check" }]
    });
    let project_report: serde_json::Value = serde_json::from_str(
        &crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
            project_options.to_string(),
        ))
        .unwrap(),
    )
    .unwrap();

    assert_eq!(project_report["reports"][0]["result"], check_report);
    for report in [&check_report, &project_report["reports"][0]["result"]] {
        let rules = report["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 1, "{report}");
        assert_eq!(rules[0]["rule"], "coverage-patch");
        assert_eq!(rules[0]["file"], "src/changed.ts");
        assert_eq!(rules[0]["line"], 3);
        assert!(
            report["advisories"].as_array().unwrap().is_empty(),
            "unchanged files must not produce advisories: {report}"
        );
    }
}

#[test]
fn check_supports_head_range_and_ignore_whitespace_eol_options() {
    use no_mistakes::test_support::{git_commit_all, git_init, materialize_saved_fixture};

    let suite = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("test-cases")
        .join("rules")
        .join("coverage-patch")
        .join("fixture")
        .join("range-and-eol");
    let repository = materialize_saved_fixture(&suite.join("base"));
    let root = repository.path();
    git_init(root);
    git_commit_all(root, "base");

    std::fs::copy(
        suite.join("commit-1").join("src").join("feature.mts"),
        root.join("src").join("feature.mts"),
    )
    .unwrap();
    git_commit_all(root, "commit 1");

    std::fs::copy(
        suite.join("commit-2").join("src").join("ws.mts"),
        root.join("src").join("ws.mts"),
    )
    .unwrap();
    git_commit_all(root, "commit 2");

    std::fs::copy(
        suite.join("workdir").join("src").join("worktree.mts"),
        root.join("src").join("worktree.mts"),
    )
    .unwrap();

    let run = |config: &str| -> serde_json::Value {
        let options = json!({ "root": root, "config": root.join(config) });
        serde_json::from_str(
            &check_json_impl(crate::options::test_json_arg(options.to_string())).unwrap(),
        )
        .unwrap()
    };

    let strict = run("eol-head-strict.yml");
    let strict_rules = strict["rules"].as_array().unwrap();
    assert_eq!(strict_rules.len(), 1);
    assert_eq!(strict_rules[0]["file"], "src/ws.mts");
    assert_eq!(strict_rules[0]["uncoveredLines"], serde_json::json!([5]));

    let ignored = run("eol-ignore.yml");
    assert!(ignored["rules"].as_array().unwrap().is_empty());

    let ranged = run("head-range.yml");
    assert!(ranged["rules"].as_array().unwrap().is_empty());
}

#[test]
fn check_and_project_share_lcov_providers() {
    use no_mistakes::test_support::{git_commit_all, git_init, materialize_saved_fixture};

    let saved = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/coverage-patch/fixture/providers");
    let repository = materialize_saved_fixture(&saved);
    let root = repository.path();
    let source = root.join("src/card.ts");
    std::fs::rename(&source, root.join("original.ts")).unwrap();
    git_init(root);
    git_commit_all(root, "base");
    std::fs::copy(saved.join("src/card.ts"), &source).unwrap();
    for (config, count) in [("mixed.yml", 2), ("providers.yml", 0)] {
        let mut options = json!({"root":root,"config":root.join(config)});
        let check: serde_json::Value = serde_json::from_str(
            &check_json_impl(crate::options::test_json_arg(options.to_string())).unwrap(),
        )
        .unwrap();
        options["reports"] = json!([{"type":"check"}]);
        let project: serde_json::Value = serde_json::from_str(
            &crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
                options.to_string(),
            ))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(project["reports"][0]["result"], check);
        assert_eq!(check["rules"].as_array().unwrap().len(), count, "{check}");
        assert!(check.get("incomplete").is_none(), "{check}");
    }
}

#[test]
fn check_and_project_share_bun_reexport_executable_lines_mode() {
    use no_mistakes::test_support::{git_commit_all, git_init, materialize_saved_fixture};

    let saved = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/coverage-patch/fixture/bun-reexports/repro");
    let repository = materialize_saved_fixture(&saved.join("base"));
    let root = repository.path();
    git_init(root);
    git_commit_all(root, "base");
    std::fs::copy(
        saved.join("change/backend/index.mts"),
        root.join("backend/index.mts"),
    )
    .unwrap();
    std::fs::copy(
        saved.join("change/backend/branch.mts"),
        root.join("backend/branch.mts"),
    )
    .unwrap();
    git_commit_all(root, "change");
    for file in [
        "uncovered.info",
        "covered.info",
        "default-head.yml",
        "executable-head-miss.yml",
        "executable-head-pass.yml",
        "invalid-mode.yml",
    ] {
        std::fs::copy(saved.join(file), root.join(file)).unwrap();
    }

    let run = |config: &str| {
        let mut options = json!({"root": root, "config": root.join(config)});
        let check: serde_json::Value = serde_json::from_str(
            &check_json_impl(crate::options::test_json_arg(options.to_string())).unwrap(),
        )
        .unwrap();
        options["reports"] = json!([{"type": "check"}]);
        let project: serde_json::Value = serde_json::from_str(
            &crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
                options.to_string(),
            ))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(project["reports"][0]["result"], check);
        check
    };

    assert!(run("default-head.yml")["rules"]
        .as_array()
        .unwrap()
        .is_empty());
    let miss = run("executable-head-miss.yml");
    let rules = miss["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 1, "{miss}");
    assert_eq!(rules[0]["file"], "backend/branch.mts");
    assert_eq!(rules[0]["line"], 2);
    assert_eq!(rules[0]["uncoveredLines"], json!([2]));
    assert!(run("executable-head-pass.yml")["rules"]
        .as_array()
        .unwrap()
        .is_empty());

    let invalid = json!({"root": root, "config": root.join("invalid-mode.yml")});
    let err = check_json_impl(crate::options::test_json_arg(invalid.to_string()))
        .unwrap_err()
        .to_string();
    assert!(err.contains("options.lcovProviderMode"), "{err}");
}
