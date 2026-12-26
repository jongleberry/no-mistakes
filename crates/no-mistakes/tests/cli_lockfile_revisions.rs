use super::*;

#[test]
fn discovers_deleted_locks_and_skips_undecodable_revisions() {
    let repo = empty_repo();
    let root = repo.path();
    let lock = root.join("Cargo.lock");
    std::fs::copy(ecosystem_lock("cargo/base.lock"), &lock).unwrap();
    git_commit(root, &["Cargo.lock"], "valid");
    std::fs::copy(ecosystem_lock("cargo/unreadable.lock"), &lock).unwrap();
    git_commit(root, &["Cargo.lock"], "unreadable");

    let output = diff_revisions(root, "HEAD~1");
    assert!(output.status.success());
    let warning = String::from_utf8_lossy(&output.stderr);
    assert!(
        warning.contains("`Cargo.lock` at ref `HEAD` is not valid UTF-8"),
        "{warning}"
    );
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report, serde_json::json!([]));

    std::fs::remove_file(lock).unwrap();
    git_commit(root, &["Cargo.lock"], "deleted");
    let output = diff_revisions(root, "HEAD~2");
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report[0]["manager"], "cargo");
    assert!(!report[0]["removed"].as_array().unwrap().is_empty());
}

fn diff_revisions(root: &Path, base: &str) -> Output {
    run(&[
        "lockfile",
        "diff",
        "--root",
        root.to_str().unwrap(),
        "--base",
        base,
        "--head",
        "HEAD",
        "--format",
        "json",
    ])
}

#[test]
fn truncated_lock_is_malformed_at_a_git_revision() {
    let repo = empty_repo();
    let root = repo.path();
    let lock = root.join("composer.lock");
    std::fs::copy(ecosystem_lock("composer/base.lock"), &lock).unwrap();
    git_commit(root, &["composer.lock"], "valid");
    std::fs::copy(ecosystem_lock("composer/truncated.lock"), &lock).unwrap();
    git_commit(root, &["composer.lock"], "truncated");

    let output = diff_revisions(root, "HEAD~1");
    assert!(output.status.success());
    let warning = String::from_utf8_lossy(&output.stderr);
    assert!(
        warning.contains("malformed composer.lock content"),
        "{warning}"
    );
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report, serde_json::json!([]));
}

#[cfg(unix)]
#[test]
fn unix_root_components_keep_literal_backslashes() {
    let dir = committed_repo("lockfile-diff-pnpm-subdir");
    let root = dir.path();
    let original = root.join("packages/api");
    let renamed = root.join(r"packages/service\api");
    std::fs::rename(&original, &renamed).unwrap();
    git_commit(root, &["-A"], "rename");
    copy_after("lockfile-diff-pnpm-subdir", &renamed.join("pnpm-lock.yaml"));
    git_commit(root, &["-A"], "update");

    let output = diff_revisions(&renamed, "HEAD~1");
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(
        report[0]["lockfile"],
        r"packages/service\api/pnpm-lock.yaml"
    );
    assert_eq!(report[0]["changed"], serde_json::json!(["lodash"]));
}

#[test]
fn a_git_tree_at_a_lockfile_path_is_reported_as_unreadable() {
    let fixture = ecosystem_lock("revision-directory");
    let dir = crate::saved_fixture::materialize_path(&fixture);
    let root = dir.path();
    git_init(root);
    git_commit(root, &["-A"], "directory");

    let output = diff_revisions(root, "HEAD");
    assert!(output.status.success());
    let warning = String::from_utf8_lossy(&output.stderr);
    assert!(
        warning.contains("`Cargo.lock` at ref `HEAD` could not be read as a file"),
        "{warning}"
    );
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report, serde_json::json!([]));
}

#[test]
fn a_ref_pointing_to_a_blob_cannot_be_used_as_a_tree() {
    let dir = empty_repo();
    let root = dir.path();
    std::fs::copy(ecosystem_lock("cargo/base.lock"), root.join("Cargo.lock")).unwrap();
    git_commit(root, &["Cargo.lock"], "package data");

    let blob = Command::new("git")
        .args(["rev-parse", "HEAD:Cargo.lock"])
        .current_dir(root)
        .output()
        .unwrap();
    assert!(blob.status.success());
    let blob = stdout(&blob);
    let discovery = diff_revisions(root, blob.trim());
    let invalid = format!(
        "base ref `{}` does not exist or does not resolve to a tree",
        blob.trim()
    );
    assert_eq!(discovery.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&discovery.stderr).contains(&invalid));
    assert!(diff_revisions(root, "HEAD^{tree}").status.success());

    let head_discovery = run(&[
        "lockfile",
        "diff",
        "--root",
        root.to_str().unwrap(),
        "--base",
        "HEAD",
        "--head",
        blob.trim(),
    ]);
    let error = String::from_utf8_lossy(&head_discovery.stderr);
    assert_eq!(head_discovery.status.code(), Some(2), "{error}");
    assert!(
        error.contains(&invalid.replacen("base ref", "head ref", 1)),
        "{error}"
    );
    assert!(head_discovery.stdout.is_empty());

    let output = run(&[
        "lockfile",
        "diff",
        "--root",
        root.to_str().unwrap(),
        "--base",
        blob.trim(),
        "--head",
        "HEAD",
        "--lockfile",
        "Cargo.lock",
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains(&invalid));
}

#[test]
fn lockfile_diff_discovers_base_only_worktree_lockfiles() {
    let dir = empty_repo();
    let root = dir.path();
    std::fs::copy(ecosystem_lock("cargo/base.lock"), root.join("Cargo.lock")).unwrap();
    git_commit(root, &["Cargo.lock"], "base lockfile");
    let removal = Command::new("git")
        .args(["rm", "Cargo.lock"])
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        removal.status.success(),
        "{}",
        String::from_utf8_lossy(&removal.stderr)
    );

    let assert_removed = |base| {
        let output = run(&[
            "lockfile",
            "diff",
            "--root",
            root.to_str().unwrap(),
            "--base",
            base,
        ]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let entries: Vec<serde_json::Value> = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0]["lockfile"], "Cargo.lock");
        assert!(entries[0]["removed"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "sample-alpha"));
    };
    assert_removed("HEAD");
    git_commit(root, &["-A"], "delete lockfile");
    assert_removed("HEAD~1");
}
