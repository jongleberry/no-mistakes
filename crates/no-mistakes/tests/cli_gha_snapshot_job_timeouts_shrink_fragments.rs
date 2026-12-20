use super::check_json_snapshot::assert_saved_fixture_with_env_and_args;
use super::saved_fixture::materialize_path;
use std::path::{Path, PathBuf};
use std::process::Command;

const RULE: &str = no_mistakes::codebase::rules::github_actions_job_timeouts::RULE_ID;

fn saved(case: &str, side: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-job-timeouts/allow-shrink-fragments")
        .join(case)
        .join(side)
}

fn git(dir: &Path, work_tree: Option<&Path>, args: &[&str]) {
    let mut command = Command::new("git");
    match work_tree {
        // Stage the saved head tree, deletions included, without copying it.
        Some(work_tree) => command
            .current_dir(work_tree)
            .arg("--git-dir")
            .arg(dir.join(".git"))
            .arg("--work-tree")
            .arg(work_tree),
        None => command.arg("-C").arg(dir),
    };
    let output = command
        .args(args)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_INDEX_FILE")
        .env("GIT_AUTHOR_NAME", "no-mistakes")
        .env("GIT_AUTHOR_EMAIL", "no-mistakes@example.com")
        .env("GIT_COMMITTER_NAME", "no-mistakes")
        .env("GIT_COMMITTER_EMAIL", "no-mistakes@example.com")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {} failed: {}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Commit the saved `base` tree, then the saved `head` tree on top of it, and
/// leave the head tree checked out. Files only present at the base are removed.
fn repo(case: &str) -> tempfile::TempDir {
    let dir = materialize_path(&saved(case, "base"));
    git(dir.path(), None, &["init", "-q", "--initial-branch=main"]);
    git(dir.path(), None, &["add", "-A"]);
    git(dir.path(), None, &["commit", "-q", "-m", "base"]);
    git(dir.path(), None, &["rm", "-rq", "."]);
    git(dir.path(), Some(&saved(case, "head")), &["add", "-A"]);
    git(dir.path(), None, &["commit", "-q", "-m", "head"]);
    git(dir.path(), None, &["checkout", "-q", "--", "."]);
    dir
}

const CASES: [&str; 19] = [
    "fragment-unchanged",
    "fragment-raised",
    "fragment-shrunk",
    "fragment-new-entry",
    "moved-named",
    "split-named",
    "moved-unnamed",
    "fragment-new-file",
    "option-line",
    "option-line-second",
    "explicit-config",
    "duplicate-name-one-file",
    "duplicate-name-across-fragments",
    "duplicate-name-root-file",
    "base-repeats-name",
    "base-repeats-name-reversed",
    "base-repeats-name-shrink",
    "duplicate-name-explicit-config",
    "explicit-above-root",
];

#[test]
fn github_actions_job_timeouts_allow_shrink_fragments_match_snapshot() {
    let repos: Vec<_> = CASES.iter().map(|case| (*case, repo(case))).collect();
    let cases: Vec<_> = repos
        .iter()
        .map(|(case, dir)| {
            // `check --config` loads one file with no discovery.
            let (root, config) = match *case {
                "explicit-config" => (dir.path().to_path_buf(), dir.path().join("ci.yml")),
                "duplicate-name-explicit-config" => {
                    (dir.path().to_path_buf(), dir.path().join("custom.yml"))
                }
                // A shared config above the check root.
                "explicit-above-root" => (dir.path().join("pkg"), dir.path().join("shared.yml")),
                _ => (dir.path().to_path_buf(), PathBuf::new()),
            };
            (*case, root, config)
        })
        .collect();
    assert_saved_fixture_with_env_and_args(
        "github_actions_job_timeouts_allow_shrink_fragments",
        &cases,
        &[],
        &["--base", "HEAD~1", "--only", RULE],
    );
}
