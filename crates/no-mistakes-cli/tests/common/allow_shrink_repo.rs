#[path = "../../../no-mistakes/src/test_support/git.rs"]
mod git;

use std::path::Path;

/// Lower-level crates cannot depend on no-mistakes for its test support.
pub fn committed_configs(names: &[&str]) -> tempfile::TempDir {
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path();
    git::git_init(root);
    for name in names {
        let saved = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/github-actions-job-timeouts/allow-shrink")
            .join(name);
        std::fs::copy(saved, root.join(".no-mistakes.yml")).unwrap();

        git::git_add_all(root);
        git::run_git(
            root,
            &[
                "-c",
                "user.name=no-mistakes tests",
                "-c",
                "user.email=no-mistakes-tests@example.invalid",
                "commit",
                "-qm",
                name,
            ],
        );
    }
    repo
}
