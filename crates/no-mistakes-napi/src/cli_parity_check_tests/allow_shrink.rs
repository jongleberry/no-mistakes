use crate::options::test_json_arg;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

fn saved(case: &str, side: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-job-timeouts/allow-shrink-fragments")
        .join(case)
        .join(side)
}

fn git(dir: &Path, work_tree: Option<&Path>, args: &[&str]) {
    let mut command = Command::new("git");
    match work_tree {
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
        .env_remove("GIT_INDEX_FILE")
        .env("GIT_AUTHOR_NAME", "no-mistakes")
        .env("GIT_AUTHOR_EMAIL", "no-mistakes@example.com")
        .env("GIT_COMMITTER_NAME", "no-mistakes")
        .env("GIT_COMMITTER_EMAIL", "no-mistakes@example.com")
        .output()
        .unwrap();
    assert!(output.status.success(), "git {}", args.join(" "));
}

/// Commit the saved `base` tree, then the saved `head` tree, and check out head.
fn repo(case: &str) -> tempfile::TempDir {
    let dir = no_mistakes::test_support::materialize_saved_fixture(&saved(case, "base"));
    git(dir.path(), None, &["init", "-q", "--initial-branch=main"]);
    git(dir.path(), None, &["add", "-A"]);
    git(dir.path(), None, &["commit", "-q", "-m", "base"]);
    git(dir.path(), None, &["rm", "-rq", "."]);
    git(dir.path(), Some(&saved(case, "head")), &["add", "-A"]);
    git(dir.path(), None, &["commit", "-q", "-m", "head"]);
    git(dir.path(), None, &["checkout", "-q", "--", "."]);
    dir
}

fn rule_findings(report: &Value) -> Vec<(String, String)> {
    report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            (
                finding["file"].as_str().unwrap().to_string(),
                finding["message"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

/// With no `config`, the batched check discovers fragments like the CLI does.
/// The resolved root config path must not be read as an explicit `--config`.
#[test]
fn batched_check_discovers_fragments_at_the_merge_base() {
    for (case, findings) in [
        ("fragment-unchanged", 0),
        ("fragment-raised", 1),
        ("moved-named", 0),
        ("split-named", 1),
        ("untargeted-duplicate-names", 1),
    ] {
        let dir = repo(case);
        let batched: Value = serde_json::from_str(
            &crate::analyze_project::analyze_project_json_impl(test_json_arg(
                json!({"root": dir.path(), "reports": [{"type": "check",
                    "only": ["github-actions-job-timeouts"], "base": "HEAD~1"}]})
                .to_string(),
            ))
            .unwrap(),
        )
        .unwrap();
        let report = &batched["reports"][0]["result"];
        assert_eq!(rule_findings(report).len(), findings, "{case}: {report}");
    }
}
