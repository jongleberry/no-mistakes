#[path = "../../../no-mistakes-cli/tests/common/allow_shrink_repo.rs"]
mod allow_shrink_repo;

use super::{
    is_partial_clone, parse_partial_clone_config, warn_if_partial_clone, PARTIAL_CLONE_STDERR_NOTE,
};
use std::path::Path;
use std::process::Command;

fn git(root: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {} failed: {}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn clone_from_origin(origin: &Path, filter: Option<&str>) -> tempfile::TempDir {
    let target = tempfile::tempdir().unwrap();
    let url = format!("file://{}", origin.display());
    let mut args = vec!["clone", "--quiet"];
    if let Some(filter) = filter {
        args.push("--filter");
        args.push(filter);
    }
    args.push(&url);
    args.push(target.path().to_str().unwrap());
    let output = Command::new("git").args(&args).output().unwrap();
    assert!(
        output.status.success(),
        "git clone failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    target
}

fn origin_repo() -> tempfile::TempDir {
    let origin = allow_shrink_repo::committed_configs(&["base-raised.yml", "head-raised.yml"]);
    git(origin.path(), &["config", "uploadpack.allowFilter", "true"]);
    origin
}

#[test]
fn parser_handles_promisor_and_partialclone_values_with_last_value_wins() {
    assert!(!parse_partial_clone_config(b""));
    assert!(!parse_partial_clone_config(b"core.bare\ntrue\0"));
    assert!(parse_partial_clone_config(
        b"remote.origin.promisor\ntrue\0"
    ));
    assert!(parse_partial_clone_config(b"remote.origin.promisor\nyes\0"));
    assert!(parse_partial_clone_config(b"remote.origin.promisor\non\0"));
    assert!(parse_partial_clone_config(b"remote.origin.promisor\n1\0"));
    assert!(parse_partial_clone_config(b"remote.origin.promisor\0"));
    assert!(parse_partial_clone_config(
        b"REMOTE.ORIGIN.PROMISOR\nTRUE\0"
    ));
    assert!(!parse_partial_clone_config(
        b"remote.origin.promisor\nfalse\0"
    ));
    assert!(!parse_partial_clone_config(b"remote.origin.promisor\nno\0"));
    assert!(!parse_partial_clone_config(
        b"remote.origin.promisor\noff\0"
    ));
    assert!(!parse_partial_clone_config(b"remote.origin.promisor\n0\0"));
    assert!(!parse_partial_clone_config(b"remote.origin.promisor\n\0"));
    assert!(!parse_partial_clone_config(
        b"remote.origin.promisor\nmaybe\0"
    ));
    assert!(!parse_partial_clone_config(
        b"remote.origin.promisor\ntrue\0remote.origin.promisor\nfalse\0"
    ));
    assert!(parse_partial_clone_config(
        b"remote.origin.promisor\nfalse\0remote.origin.promisor\ntrue\0"
    ));
    assert!(parse_partial_clone_config(
        b"extensions.partialclone\norigin\0"
    ));
    assert!(!parse_partial_clone_config(b"extensions.partialclone\n\0"));
    assert!(!parse_partial_clone_config(b"extensions.partialclone\0"));
    assert!(!parse_partial_clone_config(
        b"extensions.partialclone\norigin\0extensions.partialclone\n\0"
    ));
    assert!(!parse_partial_clone_config(
        b"remote.origin.promisor.extra\ntrue\0"
    ));
}

#[test]
fn detects_full_partial_worktree_and_override_states() {
    let origin = origin_repo();
    let full = clone_from_origin(origin.path(), None);
    let blobless = clone_from_origin(origin.path(), Some("blob:none"));
    let treeless = clone_from_origin(origin.path(), Some("tree:0"));

    assert!(!is_partial_clone(full.path()).unwrap());
    warn_if_partial_clone(full.path()).unwrap();
    assert!(is_partial_clone(blobless.path()).unwrap());
    warn_if_partial_clone(blobless.path()).unwrap();
    assert!(is_partial_clone(treeless.path()).unwrap());

    let worktree = tempfile::tempdir().unwrap();
    git(
        blobless.path(),
        &[
            "worktree",
            "add",
            "--quiet",
            "--detach",
            worktree.path().to_str().unwrap(),
            "HEAD",
        ],
    );
    assert!(is_partial_clone(worktree.path()).unwrap());

    git(
        blobless.path(),
        &["config", "remote.origin.promisor", "false"],
    );
    assert!(!is_partial_clone(blobless.path()).unwrap());

    git(
        full.path(),
        &["config", "extensions.partialclone", "origin"],
    );
    assert!(is_partial_clone(full.path()).unwrap());

    let non_git = tempfile::tempdir().unwrap();
    assert!(!is_partial_clone(non_git.path()).unwrap());
    assert!(!is_partial_clone(&non_git.path().join("missing")).unwrap());
}

#[test]
fn partial_clone_probe_propagates_deadline_timeout() {
    let origin = origin_repo();
    let full = clone_from_origin(origin.path(), None);
    let _deadline =
        no_mistakes_invocation::install_test_deadline(std::time::Duration::ZERO).unwrap();

    let error = is_partial_clone(full.path()).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::TimedOut);
}

#[test]
fn allow_shrink_base_readers_succeed_in_partial_clone() {
    let origin = origin_repo();
    let blobless = clone_from_origin(origin.path(), Some("blob:none"));
    let base_files = crate::allow_shrink::read_base_files(blobless.path(), "HEAD~1", None).unwrap();
    assert_eq!(base_files.len(), 1);
    assert_eq!(base_files[0].path, ".no-mistakes.yml");

    let blobless_single = clone_from_origin(origin.path(), Some("blob:none"));
    let config = crate::allow_shrink::read_config_at_merge_base(
        blobless_single.path(),
        &blobless_single.path().join(".no-mistakes.yml"),
        "HEAD~1",
    )
    .unwrap();
    assert!(!config.is_empty());
    assert!(PARTIAL_CLONE_STDERR_NOTE.contains("may download missing objects"));
}
