use super::super::check_json_snapshot::{assert_saved_fixture_report, rules_path};
use super::super::git_tracked_rule::git;
use super::committed_base;

const FILES: [&str; 4] = [
    "src/refund.ts",
    "src/routes/[id]/page.ts",
    "src/invoice.ts",
    "tools/seed.ts",
];

/// The baseline file or configuration, and the row, of every stale allowance.
fn stale(result: &serde_json::Value) -> Vec<(&str, &str)> {
    let rules = result["report"]["rules"].as_array().unwrap();
    rules
        .iter()
        .map(|finding| {
            assert_eq!(finding["rule"], "unused-allow-entry", "{finding}");
            let text = |key: &str| finding[key].as_str().unwrap();
            (text("file"), text("target"))
        })
        .collect()
}

#[test]
fn coverage_patch_deleted_rows_json_matches_snapshot() {
    let fixture = rules_path("coverage-patch", "fixture", "deleted-rows");
    let repository = committed_base(&fixture.join("base"));
    let root = repository.path();
    let run = |name: &str, configs: &[&'static str]| {
        let cases: Vec<_> = configs
            .iter()
            .map(|case| (*case, root.to_owned(), root.join(format!("{case}.yml"))))
            .collect();
        assert_saved_fixture_report(name, &cases, &[], &[])
    };
    let change_total = || {
        std::fs::copy(
            fixture.join("patch/src/total.ts"),
            root.join("src/total.ts"),
        )
        .unwrap();
    };

    // A sparse checkout leaves tracked files out of the work tree without deleting them.
    for file in FILES {
        git(root, &["update-index", "--skip-worktree", file]);
        std::fs::remove_file(root.join(file)).unwrap();
    }
    change_total();
    let sparse = run("coverage_patch_sparse_checkout", &["config"]);
    assert_eq!(sparse["config"]["exitCode"], 0);
    assert!(stale(&sparse["config"]).is_empty());

    for file in FILES {
        git(root, &["update-index", "--force-remove", file]);
    }
    let changed = run("coverage_patch_deleted_rows", &["config", "ignore"]);
    // `tools/seed.ts` is outside `include`, so another rule entry can own its row.
    let expected = [
        ("baseline.json", "src/refund.ts#uncovered-lines"),
        ("baseline.json", "src/routes/[id]/page.ts#uncovered-lines"),
        ("config.yml", "src/invoice.ts#uncovered-lines"),
    ];
    assert_eq!(stale(&changed["config"]), expected);
    assert_eq!(changed["config"]["exitCode"], 1);
    assert_eq!(changed["ignore"]["exitCode"], 0);

    // The change that deletes the files adds no line of its own.
    git(root, &["checkout", "--", "src/total.ts"]);
    let only = run(
        "coverage_patch_deleted_rows_only",
        &["config", "missing-baseline"],
    );
    assert_eq!(stale(&only["config"]), expected);
    assert_eq!(only["missing-baseline"]["exitCode"], 1);
    let incomplete = &only["missing-baseline"]["report"]["incomplete"][0];
    assert_eq!(incomplete["consumer"], "coverage-patch");
}

/// A partial copy has none of the files, and nothing in it says that they were deleted.
#[test]
fn coverage_patch_partial_copy_json_matches_snapshot() {
    let base = rules_path("coverage-patch", "fixture", "deleted-rows").join("base");
    let without_git = super::super::saved_fixture::materialize_path(&base);
    std::fs::remove_dir_all(without_git.path().join("src")).unwrap();
    // As when an archive is unpacked inside another repository.
    let untracked = super::super::saved_fixture::materialize_path(&base);
    std::fs::remove_dir_all(untracked.path().join("src")).unwrap();
    git(untracked.path(), &["init", "-q"]);
    let sparse = committed_base(&base);
    for file in FILES.into_iter().chain(["src/total.ts", "baseline.json"]) {
        git(sparse.path(), &["update-index", "--skip-worktree", file]);
        std::fs::remove_file(sparse.path().join(file)).unwrap();
    }
    let cases = [
        ("without-git", without_git.path()),
        ("untracked", untracked.path()),
        ("sparse-without-baseline", sparse.path()),
    ]
    .map(|(name, root)| (name, root.to_owned(), root.join("config.yml")));
    let results = assert_saved_fixture_report("coverage_patch_partial_copy", &cases, &[], &[]);
    for (name, _, _) in &cases {
        assert_eq!(results[name]["exitCode"], 0, "{name}");
        assert!(stale(&results[name]).is_empty(), "{name}");
    }
}
