use crate::lockfile::validate::packages_for_diff;
use crate::lockfile::{diff, PackageManager, ResolutionKind};
use crate::test_support::{expect_package as expect, lockfile_fixture as fixture};

#[test]
fn uv_versions_must_be_pep440() {
    assert!(packages_for_diff(PackageManager::Uv, &fixture("uv", "bad-version.lock")).is_err());
    let packages =
        packages_for_diff(PackageManager::Uv, &fixture("uv", "prerelease.lock")).unwrap();
    expect(
        &packages,
        "sample-pre",
        "1!2.0.0a1.post2.dev3+local.1",
        "",
        ResolutionKind::Registry,
    );
    expect(
        &packages,
        "sample-app",
        "",
        "lib/sample",
        ResolutionKind::Directory,
    );
}

#[test]
fn cargo_reads_legacy_root_package() {
    let packages =
        packages_for_diff(PackageManager::Cargo, &fixture("cargo", "legacy-root.lock")).unwrap();
    expect(&packages, "sample", "1.0.0", "", ResolutionKind::Workspace);
}

#[test]
fn uv_rejects_invalid_git_url() {
    assert!(packages_for_diff(PackageManager::Uv, &fixture("uv", "invalid-git-url.lock")).is_err());
}

#[test]
fn uv_rejects_a_present_source_without_a_known_kind() {
    assert!(packages_for_diff(PackageManager::Uv, &fixture("uv", "unknown-source.lock")).is_err());
}

#[test]
fn cargo_and_uv_reject_nonpositive_lockfile_format_markers() {
    for (manager, dir) in [(PackageManager::Cargo, "cargo"), (PackageManager::Uv, "uv")] {
        for name in ["negative-version.lock", "zero-version.lock"] {
            assert!(packages_for_diff(manager, &fixture(dir, name)).is_err());
        }
    }
}

#[test]
fn uv_requires_a_format_marker_and_a_git_pin() {
    for name in [
        "missing-format-version.lock",
        "unpinned-git.lock",
        "empty-rev.lock",
    ] {
        assert!(packages_for_diff(PackageManager::Uv, &fixture("uv", name)).is_err());
    }
    assert!(packages_for_diff(PackageManager::Uv, &fixture("uv", "empty.lock")).is_ok());
    let packages =
        packages_for_diff(PackageManager::Uv, &fixture("uv", "empty-fragment.lock")).unwrap();
    expect(&packages, "sample", "1.0.0", "abc123", ResolutionKind::Git);
}

#[test]
fn lockfile_parsers_reject_empty_identity_fields() {
    for (manager, dir, name) in [
        (PackageManager::Composer, "composer", "empty-dist.lock"),
        (
            PackageManager::Composer,
            "composer",
            "dist-missing-url.lock",
        ),
        (PackageManager::Gemfile, "gemfile", "bad-version.lock"),
        (PackageManager::Uv, "uv", "bad-name.lock"),
        (PackageManager::Uv, "uv", "empty-package-version.lock"),
    ] {
        assert!(
            packages_for_diff(manager, &fixture(dir, name)).is_err(),
            "{dir}/{name}"
        );
    }
    let packages = packages_for_diff(
        PackageManager::Gemfile,
        &fixture("gemfile", "unknown-header.lock"),
    )
    .unwrap();
    expect(
        &packages,
        "sample-alpha",
        "1.2.3",
        "",
        ResolutionKind::Registry,
    );
    assert!(packages.iter().all(|package| package.name != "phantom"));
    let versions = packages_for_diff(
        PackageManager::Gemfile,
        &fixture("gemfile", "prerelease.lock"),
    )
    .unwrap();
    expect(
        &versions,
        "sample-pre",
        "1.0.0.pre.1",
        "",
        ResolutionKind::Registry,
    );
    expect(
        &versions,
        "sample-platform",
        "1.2.3-x86_64-linux",
        "",
        ResolutionKind::Registry,
    );
    let directory = packages_for_diff(
        PackageManager::Uv,
        &fixture("uv", "versionless-directory.lock"),
    )
    .unwrap();
    expect(
        &directory,
        "sample-app",
        "",
        "lib/sample",
        ResolutionKind::Directory,
    );
}

#[test]
fn gemfile_base64_sha256_checksums_match_hex() {
    let base = packages_for_diff(
        PackageManager::Gemfile,
        &fixture("gemfile", "checksum-base64-base.lock"),
    )
    .unwrap();
    let encoded = packages_for_diff(
        PackageManager::Gemfile,
        &fixture("gemfile", "checksum-base64-hex.lock"),
    )
    .unwrap();
    assert_eq!(base, encoded);
    expect(
        &base,
        "sample-b64",
        "1.0.0",
        "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
        ResolutionKind::Registry,
    );
    expect(
        &base,
        "sample-url",
        "1.0.0",
        "fffefdfcfbfaf9f8f7f6f5f4f3f2f1f0efeeedecebeae9e8e7e6e5e4e3e2e1e0",
        ResolutionKind::Registry,
    );
    for name in [
        "sample-bad",
        "sample-junk",
        "sample-pad",
        "sample-unused-bits",
    ] {
        expect(&base, name, "1.0.0", "", ResolutionKind::Registry);
    }
    let head = packages_for_diff(
        PackageManager::Gemfile,
        &fixture("gemfile", "checksum-base64-head.lock"),
    )
    .unwrap();
    assert_eq!(diff(&base, &head).changed, ["sample-url"]);
}

#[test]
fn uv_accepts_implicit_pep440_spellings() {
    let packages = packages_for_diff(PackageManager::Uv, &fixture("uv", "spellings.lock")).unwrap();
    expect(
        &packages,
        "sample-implicit",
        "1.2a",
        "",
        ResolutionKind::Registry,
    );
    expect(
        &packages,
        "sample-pre",
        "1.0pre1",
        "",
        ResolutionKind::Registry,
    );
    expect(
        &packages,
        "sample-post",
        "1.0-1",
        "",
        ResolutionKind::Registry,
    );
    expect(
        &packages,
        "sample-joined",
        "1.2a.post1",
        "",
        ResolutionKind::Registry,
    );
    expect(
        &packages,
        "sample-label",
        "1.0-post1",
        "",
        ResolutionKind::Registry,
    );
    expect(
        &packages,
        "sample-dot",
        "1.2a.",
        "",
        ResolutionKind::Registry,
    );
    expect(
        &packages,
        "sample-pre-post",
        "1.2a..post1",
        "",
        ResolutionKind::Registry,
    );
    expect(
        &packages,
        "sample-post-dev",
        "1.2post..dev1",
        "",
        ResolutionKind::Registry,
    );
    expect(
        &packages,
        "sample-local",
        "v1.2+linux-x86_64",
        "",
        ResolutionKind::Registry,
    );
    assert!(packages_for_diff(PackageManager::Uv, &fixture("uv", "spelling-post.lock")).is_err());
}

#[test]
fn multiline_toml_string_does_not_invent_a_package() {
    let packages =
        packages_for_diff(PackageManager::Poetry, &fixture("poetry", "multiline.lock")).unwrap();
    assert_eq!(packages.len(), 1);
    expect(
        &packages,
        "sample-alpha",
        "1.0.0",
        "",
        ResolutionKind::Registry,
    );
    assert!(packages_for_diff(PackageManager::Cargo, &fixture("cargo", "syntax.lock")).is_err());
}

#[test]
fn poetry_validates_pep440_without_rewriting_the_version() {
    let packages = packages_for_diff(
        PackageManager::Poetry,
        &fixture("poetry", "pep440-versions.lock"),
    )
    .unwrap();
    let versions: Vec<_> = packages
        .iter()
        .map(|package| package.version.as_str())
        .collect();
    assert_eq!(versions, ["1!2.3rc1.dev2+local.1", "1.0-2"]);
    assert!(packages_for_diff(
        PackageManager::Poetry,
        &fixture("poetry", "invalid-pep440-version.lock")
    )
    .is_err());
}
