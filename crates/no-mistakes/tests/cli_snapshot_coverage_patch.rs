use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[path = "cli_snapshot_coverage_patch_exceptions.rs"]
mod exceptions;
use git2::{IndexAddOption, Repository, Signature};

pub(super) fn committed_base(base: &std::path::Path) -> tempfile::TempDir {
    let repository = super::saved_fixture::materialize_path(base);
    let root = repository.path();
    let git = Repository::init(root).unwrap();
    let mut index = git.index().unwrap();
    index.add_all(["*"], IndexAddOption::DEFAULT, None).unwrap();
    index.write().unwrap();
    let tree = git.find_tree(index.write_tree().unwrap()).unwrap();
    let author = Signature::now("Fixture", "fixture@example.invalid").unwrap();
    git.commit(Some("HEAD"), &author, &author, "base", &tree, &[])
        .unwrap();
    repository
}

#[test]
fn coverage_patch_json_matches_snapshot() {
    let base = rules_path("coverage-patch", "fixture", "base");
    let patch = rules_path("coverage-patch", "fixture", "patch");
    let repository = committed_base(&base);
    let root = repository.path();
    for file in [
        "src/main.ts",
        "src/no-report.ts",
        "src/deletion.ts",
        "src/overlap-a.ts",
        "src/overlap-b.ts",
        "src/covered.ts",
        "src/unproven.ts",
    ] {
        std::fs::copy(patch.join(file), root.join(file)).unwrap();
    }
    let config =
        no_mistakes::config::v2::load_v2_config(root, Some(&root.join("strict.yml"))).unwrap();
    let standalone = no_mistakes::codebase::rules::coverage_patch::check_with_files(
        root,
        &config,
        &[root.join("src/main.ts")],
    )
    .unwrap();
    assert_eq!(standalone.len(), 1);
    assert_eq!(standalone[0].line, 3);
    let non_commit =
        no_mistakes::config::v2::load_v2_config(root, Some(&root.join("non-commit-base.yml")))
            .unwrap();
    let error = no_mistakes::codebase::rules::coverage_patch::check_with_files(
        root,
        &non_commit,
        &[root.join("src/main.ts")],
    )
    .unwrap_err();
    assert_eq!(
        error.downcast_ref::<git2::Error>().unwrap().code(),
        git2::ErrorCode::InvalidSpec
    );

    let cases = [
        "strict",
        "deletion",
        "tight-baseline",
        "invalid-exception",
        "duplicate-baseline",
        "malformed-baseline",
        "invalid-utf8",
        "threshold",
        "baseline",
        "used-exception",
        "unused-exception",
        "redundant-exception",
        "redundant-exception-file",
        "overlapping-exceptions",
        "unproven-diff",
        "unproven-file",
        "partial-exception",
        "missing",
        "malformed",
        "missing-input",
        "invalid-threshold",
        "unknown-option",
        "invalid-base",
        "outside",
        "empty-base",
        "empty-inputs",
        "outside-input",
        "outside-baseline",
        "message",
    ]
    .map(|case| (case, root.to_owned(), root.join(format!("{case}.yml"))));
    let results = assert_saved_fixture_report("coverage_patch", &cases, &[], &[]);
    let findings = results["strict"]["report"]["rules"].as_array().unwrap();
    assert_eq!(results["strict"]["exitCode"], 1);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["line"], 3);
    assert_eq!(findings[0]["target"], "uncovered-lines");
    assert_eq!(
        results["deletion"]["report"]["rules"],
        results["strict"]["report"]["rules"]
    );
    let tight = results["tight-baseline"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(tight.len(), 1);
    assert_eq!(tight[0]["line"], 2);
    assert_eq!(tight[0]["uncoveredLines"], serde_json::json!([2, 3]));
    assert_eq!(results["invalid-exception"]["exitCode"], 2);
    assert_eq!(results["threshold"]["exitCode"], 0);
    assert_eq!(results["baseline"]["exitCode"], 0);
    exceptions::assert_unused_exception_cases(&results);
    assert_eq!(results["outside"]["exitCode"], 0);
    for case in [
        "invalid-threshold",
        "unknown-option",
        "empty-base",
        "empty-inputs",
        "outside-input",
        "outside-baseline",
    ] {
        assert_eq!(results[case]["exitCode"], 2, "{case}: {}", results[case]);
    }
    assert!(results["unknown-option"]["stderr"]
        .as_str()
        .unwrap()
        .contains("bogusOption"));
    for case in [
        "missing-input",
        "invalid-base",
        "duplicate-baseline",
        "malformed-baseline",
        "invalid-utf8",
    ] {
        assert_eq!(results[case]["exitCode"], 1, "{case}: {}", results[case]);
        assert_eq!(
            results[case]["report"]["incomplete"][0]["consumer"],
            "coverage-patch"
        );
    }
    assert_eq!(
        results["message"]["report"]["rules"][0]["message"],
        "Cover this change."
    );
    assert_eq!(results["malformed"]["exitCode"], 1);
    let malformed = results["malformed"]["report"]["rules"].as_array().unwrap();
    assert!(malformed
        .iter()
        .any(|finding| finding["file"] == "malformed.lcov" && finding["target"] == "unanalyzable"));
    let mut index = Repository::open(root).unwrap().index().unwrap();
    index
        .remove_path(std::path::Path::new("src/main.ts"))
        .unwrap();
    index.write().unwrap();
    let staged = assert_saved_fixture_report(
        "coverage_patch_staged_deletion",
        &[("staged", root.to_owned(), root.join("strict.yml"))],
        &[],
        &[],
    );
    assert_eq!(staged["staged"], results["strict"]);
    assert_eq!(results["missing"]["exitCode"], 1);
    assert_eq!(
        results["missing"]["report"]["rules"][0]["target"],
        "unanalyzable"
    );
}

#[test]
fn coverage_patch_github_format_escapes_workflow_commands() {
    let base = rules_path("coverage-patch", "fixture", "base");
    let patch = rules_path("coverage-patch", "fixture", "patch");
    let repository = super::saved_fixture::materialize_path(&base);
    let root = repository.path();
    let git = Repository::init(root).unwrap();
    let mut index = git.index().unwrap();
    index.add_all(["*"], IndexAddOption::DEFAULT, None).unwrap();
    index.write().unwrap();
    let tree = git.find_tree(index.write_tree().unwrap()).unwrap();
    let author = Signature::now("Fixture", "fixture@example.invalid").unwrap();
    git.commit(Some("HEAD"), &author, &author, "base", &tree, &[])
        .unwrap();
    std::fs::copy(patch.join("src/main.ts"), root.join("src/main.ts")).unwrap();
    let run = |config: &str, format: &str| {
        std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .current_dir(root)
            .args(["--lock-timeout", "0", "check", "--root"])
            .arg(root)
            .arg("--config")
            .arg(root.join(config))
            .args(["--format", format])
            .output()
            .unwrap()
    };
    let github = run("github-escape.yml", "github");
    assert_eq!(github.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&github.stdout),
        "::error file=src/main.ts,line=3,title=coverage-patch::Cover: this, now%0A100%25 please\n"
    );
    let human = run("github-escape.yml", "human");
    assert_eq!(human.status.code(), github.status.code());
    let clean = run("threshold.yml", "github");
    assert_eq!(clean.status.code(), Some(0));
    assert!(clean.stdout.is_empty());
}

#[test]
fn coverage_patch_rename_json_matches_snapshot() {
    let base = rules_path("coverage-patch", "fixture", "rename-base");
    let patch = rules_path("coverage-patch", "fixture", "rename-patch");
    let repository = super::saved_fixture::materialize_path(&base);
    let root = repository.path();
    let git = Repository::init(root).unwrap();
    let mut index = git.index().unwrap();
    index.add_all(["*"], IndexAddOption::DEFAULT, None).unwrap();
    index.write().unwrap();
    let tree = git.find_tree(index.write_tree().unwrap()).unwrap();
    let author = Signature::now("Fixture", "fixture@example.invalid").unwrap();
    git.commit(Some("HEAD"), &author, &author, "base", &tree, &[])
        .unwrap();
    std::fs::rename(root.join("original.ts"), root.join("moved.ts")).unwrap();
    let pure = assert_saved_fixture_report(
        "coverage_patch_rename",
        &[("pure-rename", root.to_owned(), root.join("config.yml"))],
        &[],
        &[],
    );
    assert_eq!(pure["pure-rename"]["exitCode"], 0);

    std::fs::copy(patch.join("moved.ts"), root.join("moved.ts")).unwrap();
    let edited = assert_saved_fixture_report(
        "coverage_patch_rename_edited",
        &[("rename-with-edit", root.to_owned(), root.join("config.yml"))],
        &[],
        &[],
    );
    let findings = edited["rename-with-edit"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(edited["rename-with-edit"]["exitCode"], 1);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["line"], 5);
}

#[test]
fn coverage_patch_unchanged_directives_json_matches_snapshot() {
    let base = rules_path("coverage-patch", "fixture", "unchanged-directives/base");
    let patch = rules_path("coverage-patch", "fixture", "unchanged-directives/patch");
    let repository = super::saved_fixture::materialize_path(&base);
    let root = repository.path();
    let git = Repository::init(root).unwrap();
    let mut index = git.index().unwrap();
    index.add_all(["*"], IndexAddOption::DEFAULT, None).unwrap();
    index.write().unwrap();
    let tree = git.find_tree(index.write_tree().unwrap()).unwrap();
    let author = Signature::now("Fixture", "fixture@example.invalid").unwrap();
    git.commit(Some("HEAD"), &author, &author, "base", &tree, &[])
        .unwrap();
    for file in ["src/changed.ts", "src/deletion-only.ts"] {
        std::fs::copy(patch.join(file), root.join(file)).unwrap();
    }

    let cases = ["enabled", "other-first", "disabled", "invalid-base"]
        .map(|case| (case, root.to_owned(), root.join(format!("{case}.yml"))));
    let results =
        assert_saved_fixture_report("coverage_patch_unchanged_directives", &cases, &[], &[]);
    assert_eq!(results["enabled"], results["other-first"]);
    assert_eq!(results["enabled"]["exitCode"], 0);
    let enabled_advisories = results["enabled"]["report"]["advisories"]
        .as_array()
        .unwrap();
    let enabled_keys: Vec<_> = enabled_advisories
        .iter()
        .map(|item| {
            (
                item["file"].as_str().unwrap(),
                item["line"].as_u64().unwrap(),
                item["rule"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        enabled_keys,
        vec![
            ("outside/unchanged.ts", 2, "invalid-disable-directive"),
            ("src/changed.ts", 2, "unused-disable-directive"),
            ("src/unchanged-doc.rs", 1, "invalid-disable-directive"),
        ]
    );

    let disabled_advisories = results["disabled"]["report"]["advisories"]
        .as_array()
        .unwrap();
    let disabled_files: Vec<_> = disabled_advisories
        .iter()
        .map(|item| {
            (
                item["file"].as_str().unwrap(),
                item["line"].as_u64().unwrap(),
                item["rule"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        disabled_files,
        vec![
            ("outside/unchanged.ts", 2, "invalid-disable-directive"),
            ("src/changed.ts", 2, "invalid-disable-directive"),
            ("src/changed.ts", 4, "invalid-disable-directive"),
            ("src/deletion-only.ts", 2, "invalid-disable-directive"),
            ("src/unchanged-doc.rs", 1, "invalid-disable-directive"),
            ("src/unchanged.ts", 2, "invalid-disable-directive"),
        ]
    );

    assert_eq!(results["invalid-base"]["exitCode"], 1);
    assert_eq!(
        results["invalid-base"]["report"]["incomplete"][0]["consumer"],
        "coverage-patch"
    );
    let invalid_base_advisories = results["invalid-base"]["report"]["advisories"]
        .as_array()
        .unwrap();
    let invalid_base_keys: Vec<_> = invalid_base_advisories
        .iter()
        .map(|item| {
            (
                item["file"].as_str().unwrap(),
                item["line"].as_u64().unwrap(),
                item["rule"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        invalid_base_keys,
        vec![
            ("outside/unchanged.ts", 2, "invalid-disable-directive"),
            ("src/unchanged-doc.rs", 1, "invalid-disable-directive"),
        ]
    );
}

#[test]
fn coverage_patch_declaration_only_json_matches_snapshot() {
    assert_unanalyzable_fixture_snapshot(
        "coverage_patch_declaration_only",
        "declaration-only-base",
        "declaration-only-patch",
        &[
            "src/lib.rs",
            "src/types.rs",
            "src/mixed.rs",
            "src/exec.rs",
            "src/unparseable.rs",
            "src/types.ts",
            "src/mixed.ts",
            "src/types.d.ts",
            "src/exec.ts",
            "src/unknown.py",
        ],
        &["rust-decl-only", "rust-mixed-decl-only", "ts-decl-only"],
        &[
            ("rust-executable", 4),
            ("rust-unparseable", 2),
            ("ts-executable", 4),
            ("unsupported-ext", 2),
        ],
    );
}

#[test]
fn coverage_patch_multiline_comment_only_json_matches_snapshot() {
    assert_unanalyzable_fixture_snapshot(
        "coverage_patch_multiline_comment_only",
        "multiline-comment-base",
        "multiline-comment-patch",
        &[
            "src/rust_comment_only.rs",
            "src/rust_comment_and_code.rs",
            "src/ts_comment_only.ts",
            "src/ts_comment_and_code.ts",
        ],
        &["rust-comment-only", "ts-comment-only"],
        &[("rust-comment-and-code", 5), ("ts-comment-and-code", 3)],
    );
}

fn assert_unanalyzable_fixture_snapshot(
    snapshot_name: &str,
    base_dir: &str,
    patch_dir: &str,
    patch_files: &[&str],
    pass_cases: &[&str],
    fail_cases: &[(&str, u64)],
) {
    let base = rules_path("coverage-patch", "fixture", base_dir);
    let patch = rules_path("coverage-patch", "fixture", patch_dir);
    let repository = super::saved_fixture::materialize_path(&base);
    let root = repository.path();
    let git = Repository::init(root).unwrap();
    let mut index = git.index().unwrap();
    index.add_all(["*"], IndexAddOption::DEFAULT, None).unwrap();
    index.write().unwrap();
    let tree = git.find_tree(index.write_tree().unwrap()).unwrap();
    let author = Signature::now("Fixture", "fixture@example.invalid").unwrap();
    git.commit(Some("HEAD"), &author, &author, "base", &tree, &[])
        .unwrap();
    for file in patch_files {
        std::fs::copy(patch.join(file), root.join(file)).unwrap();
    }

    let cases: Vec<_> = pass_cases
        .iter()
        .copied()
        .chain(fail_cases.iter().map(|&(case, _)| case))
        .map(|case| (case, root.to_owned(), root.join(format!("{case}.yml"))))
        .collect();
    let results = assert_saved_fixture_report(snapshot_name, &cases, &[], &[]);

    for &pass_case in pass_cases {
        assert_eq!(results[pass_case]["exitCode"], 0, "{pass_case}");
        assert!(
            results[pass_case]["report"]["rules"]
                .as_array()
                .unwrap()
                .is_empty(),
            "{pass_case}"
        );
    }
    for &(fail_case, expected_line) in fail_cases {
        assert_eq!(results[fail_case]["exitCode"], 1, "{fail_case}");
        let rules = results[fail_case]["report"]["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 1, "{fail_case}");
        assert_eq!(rules[0]["target"], "unanalyzable", "{fail_case}");
        assert_eq!(rules[0]["line"], expected_line, "{fail_case}");
    }
}

#[test]
fn coverage_patch_line_suppression_excuses_only_its_own_line() {
    let base = rules_path("coverage-patch", "fixture", "line-suppression-base");
    let patch = rules_path("coverage-patch", "fixture", "line-suppression-patch");
    let repository = committed_base(&base);
    let root = repository.path();
    for file in ["src/partial.ts", "src/all.ts", "src/file.ts"] {
        std::fs::copy(patch.join(file), root.join(file)).unwrap();
    }
    let cases = ["partial", "all", "file"]
        .map(|case| (case, root.to_owned(), root.join(format!("{case}.yml"))));
    let results = assert_saved_fixture_report("coverage_patch_line_suppression", &cases, &[], &[]);
    assert_eq!(results["partial"]["exitCode"], 1);
    let rules = results["partial"]["report"]["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0]["line"], 3);
    assert_eq!(rules[0]["uncoveredLines"], serde_json::json!([3]));
    for pass_case in ["all", "file"] {
        assert_eq!(results[pass_case]["exitCode"], 0, "{pass_case}");
        assert!(results[pass_case]["report"]["rules"]
            .as_array()
            .unwrap()
            .is_empty());
    }
}

#[test]
fn coverage_patch_aggregate_check_json_snapshot() {
    let base = rules_path("coverage-patch", "fixture", "aggregate/base");
    let patch = rules_path("coverage-patch", "fixture", "aggregate/patch");
    let repository = committed_base(&base);
    let root = repository.path();
    for file in ["small.ts", "large.ts", "excused.mts"] {
        std::fs::copy(patch.join(file), root.join(file)).unwrap();
    }
    let cases = [
        "default",
        "diff",
        "file",
        "fail",
        "overlap",
        "named",
        "invalid",
        "partial",
        "independent",
        "excused",
        "shadowed",
    ]
    .map(|case| (case, root.to_owned(), root.join(format!("{case}.yml"))));
    let results = assert_saved_fixture_report("coverage_patch_aggregate", &cases, &[], &[]);
    for case in ["default", "diff", "overlap", "excused", "shadowed"] {
        assert_eq!(results[case]["exitCode"], 0, "{case}");
    }
    for case in ["file", "fail", "independent"] {
        assert_eq!(results[case]["exitCode"], 1, "{case}");
        let findings = results[case]["report"]["rules"].as_array().unwrap();
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0]["file"], "small.ts");
        assert_eq!(findings[0]["uncoveredLines"], serde_json::json!([1]));
    }
    let message = results["fail"]["report"]["rules"][0]["message"]
        .as_str()
        .unwrap();
    for detail in ["entry 1", "4/5", "large.ts 4/4", "small.ts 0/1"] {
        assert!(message.contains(detail), "{message}");
    }
}
