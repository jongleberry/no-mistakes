use super::check_json_snapshot::assert_saved_fixture_with_env_and_args;
use std::path::{Path, PathBuf};
use std::process::Command;

const RULE: &str = no_mistakes::codebase::rules::github_actions_job_timeouts::RULE_ID;

fn saved(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-job-timeouts/allow-shrink")
        .join(name)
}

fn git(root: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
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

fn repo(commits: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q", "--initial-branch=main"]);
    for (source, dest) in commits {
        std::fs::copy(saved(source), dir.path().join(dest)).unwrap();
        git(dir.path(), &["add", dest]);
        git(dir.path(), &["commit", "-q", "-m", dest]);
    }
    dir
}

fn config(dir: &tempfile::TempDir) -> PathBuf {
    dir.path().join(".no-mistakes.yml")
}

#[test]
fn github_actions_job_timeouts_allow_shrink_matches_snapshot() {
    let raised = repo(&[
        ("base-raised.yml", ".no-mistakes.yml"),
        ("head-raised.yml", ".no-mistakes.yml"),
    ]);
    let shrunk = repo(&[
        ("base-shrink.yml", ".no-mistakes.yml"),
        ("head-shrink.yml", ".no-mistakes.yml"),
    ]);
    let below = repo(&[
        ("base-empty.yml", ".no-mistakes.yml"),
        ("head-below.yml", ".no-mistakes.yml"),
    ]);
    let exempt = repo(&[
        ("base-raised.yml", ".no-mistakes.yml"),
        ("head-exempt.yml", ".no-mistakes.yml"),
    ]);
    let missing_file = repo(&[
        ("tracked.txt", "tracked.txt"),
        ("head-raised.yml", ".no-mistakes.yml"),
    ]);
    let shifted = repo(&[
        ("base-shifted.yml", ".no-mistakes.yml"),
        ("head-shifted.yml", ".no-mistakes.yml"),
    ]);
    let commented = repo(&[
        ("base-commented.jsonc", ".no-mistakes.jsonc"),
        ("head-commented.jsonc", ".no-mistakes.jsonc"),
    ]);
    assert_saved_fixture_with_env_and_args(
        "github_actions_job_timeouts_allow_shrink",
        &[
            (
                "raised_and_new",
                raised.path().to_path_buf(),
                config(&raised),
            ),
            (
                "lower_remove_at_default",
                shrunk.path().to_path_buf(),
                config(&shrunk),
            ),
            (
                "new_below_default",
                below.path().to_path_buf(),
                config(&below),
            ),
            ("exemption", exempt.path().to_path_buf(), config(&exempt)),
            (
                "unreadable_base",
                missing_file.path().to_path_buf(),
                config(&missing_file),
            ),
            (
                "earlier_application",
                shifted.path().to_path_buf(),
                config(&shifted),
            ),
            (
                "commented_jsonc",
                commented.path().to_path_buf(),
                commented.path().join(".no-mistakes.jsonc"),
            ),
        ],
        &[],
        &["--base", "HEAD~1", "--only", RULE],
    );
    let missing_base = repo(&[("head-raised.yml", ".no-mistakes.yml")]);
    assert_saved_fixture_with_env_and_args(
        "github_actions_job_timeouts_allow_shrink_missing_base",
        &[(
            "missing_base",
            missing_base.path().to_path_buf(),
            config(&missing_base),
        )],
        &[],
        &["--only", RULE],
    );
}

#[test]
fn github_actions_job_timeouts_allow_shrink_locations() {
    let cases = [
        (
            "earlier_application",
            "base-earlier.yml",
            "head-earlier.yml",
        ),
        ("swap", "base-named.yml", "swap-named.yml"),
        ("swap_raise", "base-named.yml", "raise-named.yml"),
        (
            "base_without_a_target",
            "base-untargeted.yml",
            "head-target-added.yml",
        ),
        ("comment", "base-raised.yml", "head-comment-key.yml"),
        (
            "second_application",
            "base-duplicate-key.yml",
            "head-duplicate-key.yml",
        ),
    ];
    let repos = cases.map(|(name, base, head)| {
        (
            name,
            repo(&[(base, ".no-mistakes.yml"), (head, ".no-mistakes.yml")]),
        )
    });
    let inputs = repos
        .each_ref()
        .map(|(name, dir)| (*name, dir.path().to_path_buf(), config(dir)));
    assert_saved_fixture_with_env_and_args(
        "github_actions_job_timeouts_allow_shrink_locations",
        &inputs,
        &[],
        &["--base", "HEAD~1", "--only", RULE],
    );
}

#[test]
fn explicit_config_link_check_json_snapshot() {
    let dir = super::saved_fixture::materialize_path(&saved("links"));
    let root = dir.path();
    let link = root.join("policy.yml");
    // The fixture materializer only copies links on platforms that support them.
    if !link.is_symlink() {
        return;
    }
    git(root, &["init", "-q", "--initial-branch=main"]);
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "original policy"]);
    std::fs::rename(root.join("next.yml"), &link).unwrap();
    git(root, &["commit", "-qam", "change policy link"]);
    assert_saved_fixture_with_env_and_args(
        "explicit_config_link",
        &[
            ("retargeted", root.to_path_buf(), link),
            ("unchanged", root.to_path_buf(), root.join("new.yml")),
        ],
        &[],
        &["--base", "HEAD~1", "--only", RULE],
    );
}

#[test]
fn allow_shrink_rejects_explicit_config_outside_worktree() {
    let dir = repo(&[("tracked.txt", "tracked.txt")]);
    let outside = saved("head-raised.yml");
    let error =
        no_mistakes_rule_kernel::allow_shrink::read_base_files(dir.path(), "HEAD", Some(&outside))
            .unwrap_err();
    assert!(error.to_string().contains("outside the Git worktree"));
}
