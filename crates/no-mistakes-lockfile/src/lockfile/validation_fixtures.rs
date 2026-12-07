use super::{validate::validate_for_planning, *};
use crate::test_support::{fixture_path, fixture_text};

fn fixture(relative: &str) -> String {
    fixture_text(format!(
        "fixtures/lockfile/validation-boundaries/{relative}"
    ))
}

#[test]
fn pipfile_rejects_non_objects_and_non_string_source_fields() {
    for case in [
        "root",
        "category",
        "entry",
        "path",
        "ref",
        "subdirectory",
        "file",
        "url",
        "hg",
        "svn",
        "bzr",
    ] {
        let content = fixture(&format!("pipfile/{case}.lock"));
        let error = packages_for_diff(PackageManager::Pipfile, &content).unwrap_err();
        assert_eq!(error.kind, "lockfile-pipfile-malformed", "{case}");
    }
}

#[test]
fn go_mod_handles_non_dependency_directives_and_requires_complete_requirements() {
    let packages = packages_for_diff(PackageManager::Go, &fixture("go/directives.mod")).unwrap();
    assert_eq!(packages.len(), 1);
    assert_eq!(packages[0].name, "example.invalid/path");
    assert_eq!(packages[0].version, "v1.2.3");

    for file in ["go/missing-name.mod", "go/missing-version.mod"] {
        let error = packages_for_diff(PackageManager::Go, &fixture(file)).unwrap_err();
        assert_eq!(error.kind, "lockfile-gomod-malformed", "{file}");
    }
}

#[test]
fn cargo_validates_build_identifiers_and_preserves_malformed_git_escapes() {
    for file in ["cargo/bad-build.lock", "cargo/leading-zero.lock"] {
        let error = packages_for_diff(PackageManager::Cargo, &fixture(file)).unwrap_err();
        assert_eq!(error.kind, "lockfile-cargo-malformed", "{file}");
    }

    let packages =
        packages_for_diff(PackageManager::Cargo, &fixture("cargo/build-git.lock")).unwrap();
    let packages: Vec<_> = packages
        .iter()
        .map(|package| {
            (
                package.name.as_str(),
                package.version.as_str(),
                package.fingerprint.as_str(),
            )
        })
        .collect();
    assert_eq!(
        packages,
        [
            (
                "good",
                "1.2.3-alpha-1+build.0",
                "git+https://example.invalid/repo?branch=feature/one#abcd"
            ),
            (
                "bad-high",
                "1.2.3",
                "git+https://example.invalid/repo?branch=%x0#abcd"
            ),
            (
                "bad-low",
                "1.2.3",
                "git+https://example.invalid/repo?branch=%0x#abcd"
            ),
        ]
    );
}

#[test]
fn pnpm_requires_a_version_and_a_project_document() {
    for file in ["pnpm/missing-version.yaml", "pnpm/comment-only.yaml"] {
        let error = validate_for_planning(PackageManager::Pnpm, &fixture(file)).unwrap_err();
        assert_eq!(error.kind, "lockfile-pnpm-unsupported-schema", "{file}");
    }
}

#[test]
fn git_revision_queries_preserve_missing_repository_errors() {
    let root = fixture_path("fixtures/lockfile/validation-boundaries");
    let absent_repo = no_mistakes_invocation::RepoPath::resolve_os_path(&root, "absent");
    let errors = [
        detect_lockfiles_at_refs(&absent_repo, &root, "HEAD", "HEAD").unwrap_err(),
        detect_worktree_lockfiles(&absent_repo, &root, "HEAD", |_| false).unwrap_err(),
        git_show_file(&absent_repo, "HEAD", "bun.lock").unwrap_err(),
        git_ref_exists(&absent_repo, "HEAD").unwrap_err(),
    ];
    for error in errors {
        assert!(error.raw_os_error().is_some(), "{error}");
    }
}
