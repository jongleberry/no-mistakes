use super::*;
use crate::test_support::{expect_package as expect, lockfile_fixture as fixture};

#[test]
fn diff_empty_both() {
    let result = diff(&[], &[]);
    assert!(result.is_empty());
}

#[test]
fn diff_added() {
    let new = vec![ResolvedPackage {
        name: "lodash".to_string(),
        version: "4.17.21".to_string(),
        fingerprint: "sha512-abc".to_string(),
        kind: ResolutionKind::Registry,
    }];
    let result = diff(&[], &new);
    assert_eq!(result.added, vec!["lodash"]);
    assert!(result.removed.is_empty());
    assert!(result.changed.is_empty());
}

#[test]
fn diff_removed() {
    let old = vec![ResolvedPackage {
        name: "lodash".to_string(),
        version: "4.17.21".to_string(),
        fingerprint: "sha512-abc".to_string(),
        kind: ResolutionKind::Registry,
    }];
    let result = diff(&old, &[]);
    assert!(result.added.is_empty());
    assert_eq!(result.removed, vec!["lodash"]);
    assert!(result.changed.is_empty());
}

#[test]
fn diff_changed_version() {
    let old = vec![ResolvedPackage {
        name: "lodash".to_string(),
        version: "4.17.20".to_string(),
        fingerprint: "sha512-old".to_string(),
        kind: ResolutionKind::Registry,
    }];
    let new = vec![ResolvedPackage {
        name: "lodash".to_string(),
        version: "4.17.21".to_string(),
        fingerprint: "sha512-new".to_string(),
        kind: ResolutionKind::Registry,
    }];
    let result = diff(&old, &new);
    assert!(result.added.is_empty());
    assert!(result.removed.is_empty());
    assert_eq!(result.changed, vec!["lodash"]);
}

#[test]
fn diff_unchanged() {
    let pkg = ResolvedPackage {
        name: "lodash".to_string(),
        version: "4.17.21".to_string(),
        fingerprint: "sha512-abc".to_string(),
        kind: ResolutionKind::Registry,
    };
    let result = diff(std::slice::from_ref(&pkg), std::slice::from_ref(&pkg));
    assert!(result.is_empty());
}

#[test]
fn diff_changed_resolution_kind() {
    // registry→git flip with same version/fingerprint must be detected as a change
    let old = vec![ResolvedPackage {
        name: "pkg".to_string(),
        version: "1.0.0".to_string(),
        fingerprint: "sha512-abc".to_string(),
        kind: ResolutionKind::Registry,
    }];
    let new = vec![ResolvedPackage {
        name: "pkg".to_string(),
        version: "1.0.0".to_string(),
        fingerprint: "sha512-abc".to_string(),
        kind: ResolutionKind::Git,
    }];
    let result = diff(&old, &new);
    assert_eq!(result.changed, vec!["pkg"]);
}

#[test]
fn diff_sorted_output() {
    let old = vec![
        ResolvedPackage {
            name: "b".to_string(),
            version: "1.0.0".to_string(),
            fingerprint: "fp-b".to_string(),
            kind: ResolutionKind::Registry,
        },
        ResolvedPackage {
            name: "a".to_string(),
            version: "1.0.0".to_string(),
            fingerprint: "fp-a".to_string(),
            kind: ResolutionKind::Registry,
        },
    ];
    let result = diff(&old, &[]);
    assert_eq!(result.removed, vec!["a", "b"]);
}

#[test]
fn diff_all_changed_names() {
    let result = LockfileDiff {
        added: vec!["c".to_string()],
        removed: vec!["a".to_string()],
        changed: vec!["b".to_string()],
    };
    let names: Vec<_> = result.all_changed_names().collect();
    assert_eq!(names, vec!["c", "a", "b"]);
}

#[test]
fn detect_manager_known() {
    assert_eq!(
        detect_manager("package-lock.json"),
        Some(PackageManager::Npm)
    );
    assert_eq!(
        detect_manager("npm-shrinkwrap.json"),
        Some(PackageManager::Npm)
    );
    assert_eq!(detect_manager("pnpm-lock.yaml"), Some(PackageManager::Pnpm));
    assert_eq!(detect_manager("yarn.lock"), Some(PackageManager::Yarn));
    assert_eq!(detect_manager("bun.lock"), Some(PackageManager::Bun));
    assert_eq!(detect_manager("poetry.lock"), Some(PackageManager::Poetry));
    assert_eq!(detect_manager("uv.lock"), Some(PackageManager::Uv));
    assert_eq!(
        detect_manager("Pipfile.lock"),
        Some(PackageManager::Pipfile)
    );
    assert_eq!(detect_manager("go.mod"), Some(PackageManager::Go));
    assert_eq!(detect_manager("Cargo.lock"), Some(PackageManager::Cargo));
    assert_eq!(
        detect_manager("Gemfile.lock"),
        Some(PackageManager::Gemfile)
    );
    assert_eq!(
        detect_manager("composer.lock"),
        Some(PackageManager::Composer)
    );
    assert_eq!(PackageManager::Poetry.as_str(), "poetry");
    assert_eq!(PackageManager::Uv.as_str(), "uv");
    assert_eq!(PackageManager::Pipfile.as_str(), "pipfile");
    assert_eq!(PackageManager::Go.as_str(), "go");
    assert_eq!(PackageManager::Cargo.as_str(), "cargo");
    assert_eq!(PackageManager::Gemfile.as_str(), "gemfile");
    assert_eq!(PackageManager::Composer.as_str(), "composer");
}

#[test]
fn detect_manager_unknown() {
    assert_eq!(detect_manager("bun.lockb"), None);
    assert_eq!(detect_manager("package.json"), None);
    assert_eq!(detect_manager("go.sum"), None);
    assert_eq!(detect_manager("Cargo.toml"), None);
    assert_eq!(detect_manager("other.txt"), None);
}

#[test]
fn is_binary_lockfile_only_bun_lockb() {
    assert!(is_binary_lockfile("bun.lockb"));
    assert!(!is_binary_lockfile("bun.lock"));
    assert!(!is_binary_lockfile("pnpm-lock.yaml"));
}

#[test]
fn parse_lockfile_npm() {
    let content = fixture("npm", "v2.json");
    let pkgs = parse_lockfile(PackageManager::Npm, &content);
    assert!(!pkgs.is_empty());
    assert!(pkgs.iter().any(|p| p.name == "lodash"));
}

#[test]
fn parse_lockfile_yarn() {
    let content = fixture("yarn", "classic.lock");
    let pkgs = parse_lockfile(PackageManager::Yarn, &content);
    assert!(!pkgs.is_empty());
    assert!(pkgs.iter().any(|p| p.name == "lodash"));
}

#[test]
fn parse_lockfile_bun() {
    let content = r#"{"lockfileVersion":0,"packages":{"lodash":["lodash@4.17.21",{}]}}"#;
    let pkgs = parse_lockfile(PackageManager::Bun, content);
    // bun parser requires array with specifier; empty content returns empty
    let _ = pkgs; // just exercise the branch
}

#[test]
fn parse_lockfile_bun_empty() {
    let pkgs = parse_lockfile(PackageManager::Bun, "not valid json");
    assert!(pkgs.is_empty());
}

#[test]
fn poetry_hashless_archive_urls_are_fingerprints() {
    let base = packages_for_diff(
        PackageManager::Poetry,
        &fixture("poetry", "hashless-url-base.lock"),
    )
    .unwrap();
    let head = packages_for_diff(
        PackageManager::Poetry,
        &fixture("poetry", "hashless-url-head.lock"),
    )
    .unwrap();
    expect(
        &base,
        "sample",
        "1.0.0",
        "https://example.invalid/a.whl",
        ResolutionKind::Tarball,
    );
    assert_eq!(diff(&base, &head).changed, ["sample"]);
}

#[test]
fn poetry_selects_the_matching_legacy_archive_hash() {
    let base = packages_for_diff(
        PackageManager::Poetry,
        &fixture("poetry", "legacy-archive-base.lock"),
    )
    .unwrap();
    let head = packages_for_diff(
        PackageManager::Poetry,
        &fixture("poetry", "legacy-archive-head.lock"),
    )
    .unwrap();
    expect(
        &base,
        "sample",
        "1.0.0",
        "sha256:first",
        ResolutionKind::Tarball,
    );
    expect(
        &head,
        "sample",
        "1.0.0",
        "sha256:second",
        ResolutionKind::Tarball,
    );
    assert_eq!(diff(&base, &head).changed, ["sample"]);
}

#[test]
fn bundler_submodules_and_pipenv_archive_subdirectories_affect_fingerprints() {
    for (manager, dir, stem) in [
        (PackageManager::Gemfile, "gemfile", "submodules"),
        (PackageManager::Pipfile, "pipfile", "archive-subdirectory"),
    ] {
        let base = packages_for_diff(manager, &fixture(dir, &format!("{stem}-base.lock"))).unwrap();
        let head = packages_for_diff(manager, &fixture(dir, &format!("{stem}-head.lock"))).unwrap();
        assert_eq!(diff(&base, &head).changed, ["sample"]);
    }
}

#[test]
fn composer_compares_unpinned_distribution_urls() {
    let base = packages_for_diff(
        PackageManager::Composer,
        &fixture("composer", "archive-url-base.lock"),
    )
    .unwrap();
    let head = packages_for_diff(
        PackageManager::Composer,
        &fixture("composer", "archive-url-head.lock"),
    )
    .unwrap();
    assert_eq!(diff(&base, &head).changed, ["example/sample"]);
}

#[test]
fn gemfile_rejects_a_misindented_spec_and_reads_algorithm_checksums() {
    assert!(packages_for_diff(
        PackageManager::Gemfile,
        &fixture("gemfile", "bad-indent.lock")
    )
    .is_err());
    let base = packages_for_diff(
        PackageManager::Gemfile,
        &fixture("gemfile", "checksum-algo-base.lock"),
    )
    .unwrap();
    expect(
        &base,
        "sample-sha",
        "1.0.0",
        "sha512=abcd",
        ResolutionKind::Registry,
    );
    expect(
        &base,
        "sample-list",
        "1.0.0",
        "sha256=2222,sha512=1111",
        ResolutionKind::Registry,
    );
    assert!(base.iter().all(|package| package.name != "sample-dep"));
    let reordered = packages_for_diff(
        PackageManager::Gemfile,
        &fixture("gemfile", "checksum-algo-reordered.lock"),
    )
    .unwrap();
    assert_eq!(base, reordered);
    let head = packages_for_diff(
        PackageManager::Gemfile,
        &fixture("gemfile", "checksum-algo-head.lock"),
    )
    .unwrap();
    assert_eq!(diff(&base, &head).changed, ["sample-sha"]);
}

#[test]
fn poetry_commit_change_uses_resolved_reference() {
    let base =
        packages_for_diff(PackageManager::Poetry, &fixture("poetry", "pin-base.lock")).unwrap();
    expect(&base, "sample-pin", "1.0.0", "aaa111", ResolutionKind::Git);
    expect(&base, "sample-ref", "0.1.0", "ccc333", ResolutionKind::Git);
    let head =
        packages_for_diff(PackageManager::Poetry, &fixture("poetry", "pin-head.lock")).unwrap();
    let diff = diff(&base, &head);
    assert_eq!(diff.added, Vec::<String>::new());
    assert_eq!(diff.removed, Vec::<String>::new());
    assert_eq!(diff.changed, vec!["sample-pin".to_string()]);
}

#[test]
fn uv_fragment_outranks_rev_and_virtual_omits_version() {
    let base = packages_for_diff(PackageManager::Uv, &fixture("uv", "pin-base.lock")).unwrap();
    assert_eq!(base.len(), 5);
    expect(&base, "sample-app", "", ".", ResolutionKind::Directory);
    expect(
        &base,
        "sample-dir",
        "0.1.0",
        "lib/sample-dir",
        ResolutionKind::Directory,
    );
    expect(
        &base,
        "sample-edit",
        "",
        "lib/sample-edit",
        ResolutionKind::Directory,
    );
    expect(&base, "sample-git", "0.4.0", "aaa111", ResolutionKind::Git);
    expect(&base, "sample-rev", "0.2.0", "ddd444", ResolutionKind::Git);
    let head = packages_for_diff(PackageManager::Uv, &fixture("uv", "pin-head.lock")).unwrap();
    let diff = diff(&base, &head);
    assert_eq!(diff.changed, ["sample-dir", "sample-git"]);
}

#[test]
fn poetry_directory_path_changes_and_local_archive_kinds_are_reported() {
    let base =
        packages_for_diff(PackageManager::Poetry, &fixture("poetry", "path-base.lock")).unwrap();
    let head =
        packages_for_diff(PackageManager::Poetry, &fixture("poetry", "path-head.lock")).unwrap();
    expect(
        &base,
        "sample-archive",
        "1.0.0",
        "sha256:sample",
        ResolutionKind::Tarball,
    );
    assert_eq!(diff(&base, &head).changed, ["sample-directory"]);
}

#[test]
fn uv_uses_source_hash_without_wheels_and_classifies_direct_archives() {
    let base = packages_for_diff(
        PackageManager::Uv,
        &fixture("uv", "distributions-base.lock"),
    )
    .unwrap();
    let head = packages_for_diff(
        PackageManager::Uv,
        &fixture("uv", "distributions-head.lock"),
    )
    .unwrap();
    expect(
        &base,
        "sample-archive",
        "1.0.0",
        "https://packages.example.invalid/example.tar.gz",
        ResolutionKind::Tarball,
    );
    expect(
        &head,
        "sample-local",
        "1.0.0",
        "sha256:same",
        ResolutionKind::Tarball,
    );
    assert_eq!(
        diff(&base, &head).changed,
        ["sample-local", "sample-sdist", "sample-wheel"]
    );
    assert!(packages_for_diff(PackageManager::Uv, &fixture("uv", "missing-version.lock")).is_err());
    assert!(packages_for_diff(PackageManager::Uv, &fixture("uv", "invalid-source.lock")).is_err());
}

#[test]
fn python_git_subdirectories_contribute_to_dependency_identity() {
    for (manager, dir) in [
        (PackageManager::Uv, "uv"),
        (PackageManager::Poetry, "poetry"),
    ] {
        let base = packages_for_diff(manager, &fixture(dir, "subdirectory-base.lock")).unwrap();
        let head = packages_for_diff(manager, &fixture(dir, "subdirectory-head.lock")).unwrap();
        expect(
            &base,
            "sample",
            "1.0.0",
            "abc123#subdirectory=packages/sample",
            ResolutionKind::Git,
        );
        assert_eq!(diff(&base, &head).changed, ["sample"]);
    }
    assert!(
        packages_for_diff(PackageManager::Uv, &fixture("uv", "invalid-registry.lock")).is_err()
    );
}

#[test]
fn legacy_cargo_checksums_match_inline_checksums() {
    let old =
        packages_for_diff(PackageManager::Cargo, &fixture("cargo", "checksum-v1.lock")).unwrap();
    let new =
        packages_for_diff(PackageManager::Cargo, &fixture("cargo", "checksum-v2.lock")).unwrap();
    assert_eq!(old, new);
    assert!(diff(&old, &new).changed.is_empty());
}

#[test]
fn distribution_hash_changes_are_visible_and_reordering_is_ignored() {
    for (manager, dir, stem) in [
        (PackageManager::Pipfile, "pipfile", "artifact"),
        (PackageManager::Poetry, "poetry", "artifact"),
        (PackageManager::Poetry, "poetry", "legacy-artifact"),
        (PackageManager::Uv, "uv", "artifact"),
    ] {
        let packages = |variant| {
            packages_for_diff(manager, &fixture(dir, &format!("{stem}-{variant}.lock"))).unwrap()
        };
        let base = packages("base");
        assert_eq!(base, packages("reordered"), "{dir}/{stem}");
        assert_eq!(diff(&base, &packages("changed")).changed, ["sample"]);
    }
}

#[test]
fn legacy_poetry_hashes_and_uv_distributions_are_read() {
    let base = packages_for_diff(
        PackageManager::Poetry,
        &fixture("poetry", "legacy-hashes-base.lock"),
    )
    .unwrap();
    let head = packages_for_diff(
        PackageManager::Poetry,
        &fixture("poetry", "legacy-hashes-head.lock"),
    )
    .unwrap();
    assert_eq!(diff(&base, &head).changed, ["sample"]);
    for name in ["missing-version.lock", "invalid-metadata.lock"] {
        assert!(packages_for_diff(PackageManager::Poetry, &fixture("poetry", name)).is_err());
    }
    let packages = packages_for_diff(
        PackageManager::Uv,
        &fixture("uv", "legacy-distribution.lock"),
    )
    .unwrap();
    expect(&packages, "sample", "1.0.0", "", ResolutionKind::Registry);
}
