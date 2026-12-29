use super::walk_files;
use crate::codebase::ts_source::relative_slash_path;
use crate::test_support::materialize_gitignore_fixture;

fn ancestor_star_repo(with_worktree_git: bool) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = materialize_gitignore_fixture("ancestor-star-ignore");
    let repo = dir.path().join("repo");
    if with_worktree_git {
        std::fs::rename(repo.join(".git.fixture"), repo.join(".git")).unwrap();
    }
    (dir, repo)
}

#[test]
fn ancestor_star_gitignore_does_not_hide_ad_hoc_directory_files() {
    // A relative root bounds the walker's lexical .git search at the fixture.
    // Change cwd only in a child so parallel tests keep their working directory.
    const CHILD: &str = "NO_MISTAKES_AD_HOC_WALK_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let (dir, repo) = ancestor_star_repo(false);
        std::fs::rename(repo.join(".gitignore.fixture"), repo.join(".gitignore")).unwrap();
        let thread = std::thread::current();
        let name = thread.name().unwrap();
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name, "--nocapture"])
            .current_dir(dir.path())
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(
            String::from_utf8_lossy(&output.stdout).contains(name),
            "{output:?}"
        );
        return;
    }

    let repo = std::path::Path::new("repo");
    assert!(!repo.join(".git").exists());
    let files: Vec<String> = walk_files(repo, &[])
        .iter()
        .map(|path| relative_slash_path(repo, path))
        .collect();
    assert_eq!(files, ["src/visible.mts"]);
}

#[test]
fn ancestor_star_gitignore_does_not_hide_git_worktree_files() {
    let (_dir, repo) = ancestor_star_repo(true);
    let files: Vec<String> = walk_files(&repo, &[])
        .iter()
        .map(|path| relative_slash_path(&repo, path))
        .collect();
    assert!(files.contains(&"src/visible.mts".to_string()), "{files:?}");
}
