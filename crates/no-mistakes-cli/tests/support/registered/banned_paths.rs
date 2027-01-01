use crate::{check_runner, codebase, config, test_support};
use codebase::rules::BANNED_PATHS;
use config::v2::NoMistakesConfig;
use no_mistakes_register_quality::path_layout::banned_paths::check_with_files;
use std::path::{Path, PathBuf};
use std::process::Command;

fn fixture_root(name: &str) -> PathBuf {
    codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/banned-paths/fixture")
            .join(name),
    )
}

fn run_git(root: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .env_remove("GIT_DIR")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {} failed: {}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn banned_paths_fixture() -> tempfile::TempDir {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/gitignore/banned-paths-tracked-only");
    let dir = test_support::materialize_saved_fixture(&source);
    run_git(dir.path(), &["init", "-q", "--initial-branch=main"]);
    run_git(dir.path(), &["add", ".no-mistakes.yml", "tracked.patch"]);
    dir
}

fn banned_path_files(root: &Path) -> Vec<String> {
    check_runner::run_all_with_evidence(root.to_path_buf(), None, None, false, false)
        .unwrap()
        .rules
        .into_iter()
        .filter(|finding| finding.rule == BANNED_PATHS)
        .map(|finding| finding.file)
        .collect()
}

#[test]
fn repository_application_bypasses_skips_but_project_application_does_not() {
    let root = fixture_root("fail");
    let external_root = root.parent().unwrap().join("external-project");
    let config: NoMistakesConfig = serde_yaml::from_str(&format!(
        r#"
projects:
  external:
    root: '{}'
rules:
  - rule: banned-paths
    scope: repository
    projects: [external]
    options:
      bannedPaths:
        - glob: build/repository.patch
        - glob: build/combined.patch
  - rule: banned-paths
    projects: [external]
    options:
      bannedPaths:
        - glob: build/project.patch
"#,
        external_root.display().to_string().replace('\'', "''")
    ))
    .unwrap();
    let files = vec![
        root.join("build/repository.patch"),
        external_root.join("build/combined.patch"),
        external_root.join("build/project.patch"),
    ];

    let findings = check_with_files(&root, &config, &files).unwrap();

    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, "build/repository.patch");
}

#[test]
fn standalone_banned_paths_adds_only_tracked_entries_from_source_skips() {
    let fixture = test_support::materialize_gitignore_fixture("banned-paths-source-skips");
    test_support::git_init(fixture.path());
    test_support::git_add_all(fixture.path());
    run_git(
        fixture.path(),
        &[
            "rm",
            "--cached",
            "--",
            "build/blocked.patch",
            "nested/blocked.patch",
        ],
    );

    let findings = codebase::rules::run_filesystem_rules(fixture.path(), None).unwrap();
    let files = findings
        .iter()
        .filter(|finding| finding.rule == BANNED_PATHS)
        .map(|finding| finding.file.as_str())
        .collect::<Vec<_>>();

    assert_eq!(
        files,
        vec![
            "dist/blocked.patch",
            "fixtures/blocked.patch",
            "target/blocked.patch",
        ]
    );
}

#[test]
fn dispatch_with_files_keeps_supplied_banned_paths_authoritative() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/gitignore/banned-paths-tracked-only");
    let fixture = test_support::materialize_saved_fixture(&source);
    let supplied = fixture.path().join("untracked-visible.patch");

    let findings = codebase::rules::run_filesystem_rules_with_files(
        fixture.path(),
        Some(&fixture.path().join(".no-mistakes.yml")),
        std::slice::from_ref(&supplied),
    )
    .unwrap();

    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].rule, BANNED_PATHS);
    assert_eq!(findings[0].file, "untracked-visible.patch");
}

#[test]
fn banned_paths_uses_the_git_index_and_keeps_tracked_ignored_files() {
    let dir = banned_paths_fixture();
    assert_eq!(banned_path_files(dir.path()), ["tracked.patch"]);

    std::fs::rename(
        dir.path().join("gitignore-after.fixture"),
        dir.path().join(".gitignore"),
    )
    .unwrap();
    run_git(dir.path(), &["add", ".gitignore"]);

    assert_eq!(banned_path_files(dir.path()), ["tracked.patch"]);
}

#[test]
fn banned_paths_uses_ignore_aware_files_outside_git() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/gitignore/banned-paths-tracked-only");
    let dir = test_support::materialize_saved_fixture(&source);
    std::fs::rename(
        dir.path().join("gitignore-after.fixture"),
        dir.path().join(".gitignore"),
    )
    .unwrap();

    assert_eq!(banned_path_files(dir.path()), ["untracked-visible.patch"]);
}

#[test]
fn finite_set_effort_propagates_source_and_remaining_rule_errors() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/check-runner/finite-set-effort/fixture"),
    );
    let run = |config: &str| {
        check_runner::run_all_with_options(
            root.clone(),
            Some(root.join(config)),
            None,
            false,
            false,
            check_runner::AnalysisOptions::default(),
        )
    };
    let report = run("missing-source-ignore.yml").unwrap();
    assert!(report
        .incomplete
        .iter()
        .any(|failure| failure.message.contains("absent.ts")));
    let error = run("remaining-rule-error.yml")
        .err()
        .expect("invalid sibling options must abort");
    assert!(error.to_string().contains("banned-paths"), "{error:#}");
}
