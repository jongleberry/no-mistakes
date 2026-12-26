use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};
use git2::{IndexAddOption, Repository, Signature};

fn commit_all(git: &Repository, message: &str) {
    let mut index = git.index().unwrap();
    index.add_all(["*"], IndexAddOption::DEFAULT, None).unwrap();
    index.write().unwrap();
    let tree = git.find_tree(index.write_tree().unwrap()).unwrap();
    let author = Signature::now("Fixture", "fixture@example.invalid").unwrap();
    let parent = git.head().ok().and_then(|head| head.peel_to_commit().ok());
    let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();
    git.commit(Some("HEAD"), &author, &author, message, &tree, &parents)
        .unwrap();
}

#[test]
fn coverage_patch_range_and_eol_json_matches_snapshot() {
    let suite = rules_path("coverage-patch", "fixture", "range-and-eol");
    let repository = super::saved_fixture::materialize_path(&suite.join("base"));
    let root = repository.path();
    let git = Repository::init(root).unwrap();
    commit_all(&git, "base");

    std::fs::copy(
        suite.join("commit-1").join("src").join("feature.mts"),
        root.join("src").join("feature.mts"),
    )
    .unwrap();
    commit_all(&git, "commit 1");

    std::fs::copy(
        suite.join("commit-2").join("src").join("ws.mts"),
        root.join("src").join("ws.mts"),
    )
    .unwrap();
    commit_all(&git, "commit 2");

    std::fs::copy(
        suite.join("workdir").join("src").join("worktree.mts"),
        root.join("src").join("worktree.mts"),
    )
    .unwrap();

    let cases = [
        (
            "eol-head-strict",
            root.to_owned(),
            root.join("eol-head-strict.yml"),
        ),
        ("eol-ignore", root.to_owned(), root.join("eol-ignore.yml")),
        ("head-range", root.to_owned(), root.join("head-range.yml")),
        (
            "workdir-default",
            root.to_owned(),
            root.join("workdir-default.yml"),
        ),
    ];
    let results = assert_saved_fixture_report("coverage_patch_range_and_eol", &cases, &[], &[]);

    assert_eq!(results["eol-head-strict"]["exitCode"], 1);
    let strict_rules = results["eol-head-strict"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(strict_rules.len(), 1);
    assert_eq!(strict_rules[0]["file"], "src/ws.mts");
    assert_eq!(strict_rules[0]["line"], 5);
    assert_eq!(strict_rules[0]["uncoveredLines"], serde_json::json!([5]));

    assert_eq!(results["eol-ignore"]["exitCode"], 0);
    assert!(results["eol-ignore"]["report"]["rules"]
        .as_array()
        .unwrap()
        .is_empty());

    assert_eq!(results["head-range"]["exitCode"], 0);
    assert!(results["head-range"]["report"]["rules"]
        .as_array()
        .unwrap()
        .is_empty());

    assert_eq!(results["workdir-default"]["exitCode"], 1);
    let workdir_rules = results["workdir-default"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(workdir_rules.len(), 1);
    assert_eq!(workdir_rules[0]["file"], "src/worktree.mts");
    assert_eq!(workdir_rules[0]["line"], 3);
    assert_eq!(workdir_rules[0]["uncoveredLines"], serde_json::json!([3]));
}
