use super::*;

#[test]
fn baseline_ratchet_rejects_staged_deletion_with_normalized_path() {
    reject_deletion(
        "current",
        ".no-mistakes/.baseline.json",
        &[
            "--config",
            "baseline-without-checks.yml",
            "--write-baseline",
        ],
    );
    reject_deletion("json-lines", ".sites.jsonl", &["--write-baseline"]);
}

fn reject_deletion(case: &str, file: &str, args: &[&str]) {
    use super::super::git_tracked_rule::{git, materialize_tracked};
    let current = materialize_tracked(&fixture(case));
    let root = current.path();
    if case == "json-lines" {
        fs::copy(fixture("json-lines-data/two.jsonl"), root.join(file)).unwrap();
        git(root, &["add", "--", file]);
    }
    git(
        root,
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "-qm",
            "Track fixture baseline",
        ],
    );
    let baseline = root.join(file);
    fs::remove_file(&baseline).unwrap();
    for stage in [false, true] {
        if stage {
            git(root, &["add", "-u", "--", file]);
        }
        let output = invoke(root, "json", args);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr)
            .contains("restore the tracked check baseline before rewriting it"));
        assert!(!baseline.exists());
    }
}

#[test]
fn baseline_ratchet_rejects_invalid_paths_and_documents_before_writing() {
    let root = fixture("errors");
    for (config, error) in [
        ("invalid.yml", "duplicate check baseline entry"),
        (
            "unknown-version.yml",
            "unsupported check baseline version 2",
        ),
        ("unknown-kind.yml", "unknown check baseline kind"),
        ("empty-advisory-kind.yml", "unknown check baseline kind"),
        (
            "short-fingerprint.yml",
            "invalid check baseline fingerprint",
        ),
        (
            "uppercase-fingerprint.yml",
            "invalid check baseline fingerprint",
        ),
        ("zero-count.yml", "check baseline count must be positive"),
        (
            "overflow.yml",
            "check baseline count total overflows for kind `unanalyzable`",
        ),
        (
            "noncanonical-entry.yml",
            "check baseline entry file must be normalized",
        ),
        (
            "escaping-entry.yml",
            "must be a non-empty repository-relative path",
        ),
        ("malformed.yml", "read check baseline `malformed.json`"),
        (
            "escaping.yml",
            "must be a non-empty repository-relative path",
        ),
        ("none.yml", "requires baselineRatchet"),
        ("directory.yml", "must be a regular file"),
        ("file-parent.yml", "inspect baseline path"),
        (
            "config-fragment.yml",
            "baselineRatchet destination must be outside config discovery",
        ),
        (
            "config-destination.yml",
            "baselineRatchet destination must be outside config discovery",
        ),
        (
            "git-metadata.yml",
            "baseline destination must be outside Git metadata",
        ),
    ] {
        let output = invoke(&root, "json", &["--config", config, "--write-baseline"]);
        assert!(!output.status.success());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(error), "{stderr}");
    }
}

#[cfg(unix)]
#[test]
fn baseline_ratchet_rejects_a_symlink_to_a_file_outside_the_root() {
    let root = fixture("errors");
    let output = invoke(
        &root,
        "json",
        &["--config", "outside-symlink.yml", "--write-baseline"],
    );
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("baseline file must stay inside the repository"),
        "{stderr}"
    );
}

#[cfg(unix)]
#[test]
fn baseline_ratchet_rejects_canonical_git_metadata_and_config_aliases() {
    use super::super::git_tracked_rule::git;
    let fixture = super::super::saved_fixture::materialize_path(&fixture("path-aliases"));
    let root = fixture.path();
    git(root, &["init", "-q", "--initial-branch=main"]);

    let output = invoke(root, "json", &["--config", "git-alias.yml"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("baseline destination must be outside Git metadata"),
        "{stderr}"
    );

    let output = invoke(
        root,
        "json",
        &["--config", "config-alias.yml", "--write-baseline"],
    );
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("baselineRatchet destination must be outside config discovery"),
        "{stderr}"
    );
    assert!(!root.join(".no-mistakes.yml").exists());
}
