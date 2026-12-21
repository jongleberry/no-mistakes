use super::test_support::{config, fixture_root, package_files};
use super::*;

#[test]
fn unsupported_lockfile_emits_config_finding() {
    let root = fixture_root("lockfile-alias");
    let files = package_files(&root, &["package.json", "packages/app/package.json"]);

    let findings = check_with_files(
        &root,
        &config("packages: [\"@acme/app\"]\nforbidden: [\"@acme/secret\"]\nlockfile: Cargo.lock\n"),
        &files,
    )
    .unwrap();

    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, ".no-mistakes.yml");
    assert!(findings[0].message.contains("is unsupported"));
}

#[test]
fn binary_bun_lockfile_emits_config_finding() {
    let root = fixture_root("bun-lockb-binary");
    let files = package_files(&root, &["package.json", "packages/app/package.json"]);

    let findings = check_with_files(
        &root,
        &config("packages: [\"@acme/app\"]\nforbidden: [\"@acme/secret\"]\nlockfile: bun.lockb\n"),
        &files,
    )
    .unwrap();

    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, ".no-mistakes.yml");
    assert!(findings[0].message.contains("binary bun.lockb"));
}

#[test]
fn unreadable_lockfile_emits_config_finding() {
    let root = fixture_root("lockfile-alias");
    let files = package_files(&root, &["package.json", "packages/app/package.json"]);

    let findings = check_with_files(
        &root,
        &config("packages: [\"@acme/app\"]\nforbidden: [\"@acme/secret\"]\nlockfile: missing/pnpm-lock.yaml\n"),
        &files,
    )
    .unwrap();

    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, ".no-mistakes.yml");
    assert!(findings[0].message.contains("could not read lockfile"));
}

#[test]
fn lockfile_without_importers_emits_config_finding() {
    let root = fixture_root("lockfile-alias");
    let files = package_files(&root, &["package.json", "packages/app/package.json"]);

    let findings = check_with_files(
        &root,
        &config("packages: [\"@acme/app\"]\nforbidden: [\"@acme/secret\"]\nlockfile: no-importers/pnpm-lock.yaml\n"),
        &files,
    )
    .unwrap();

    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, ".no-mistakes.yml");
    assert!(findings[0].message.contains("has no pnpm importers"));
}

#[test]
fn lockfile_missing_workspace_importer_emits_config_finding() {
    let root = fixture_root("lockfile-alias");
    let files = package_files(&root, &["package.json", "packages/app/package.json"]);

    let findings = check_with_files(
        &root,
        &config("packages: [\"@acme/app\"]\nforbidden: [\"@acme/secret\"]\nlockfile: missing-importer/pnpm-lock.yaml\n"),
        &files,
    )
    .unwrap();

    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, ".no-mistakes.yml");
    assert!(findings[0].message.contains("missing importer"));
}

#[test]
fn lockfile_dependency_types_reject_unknown_dependency_type() {
    let root = fixture_root("lockfile-dependency-types");
    let files = package_files(&root, &["package.json", "packages/app/package.json"]);

    let findings = check_with_files(
        &root,
        &config(
            "packages: [\"@acme/app\"]\nforbidden: [\"@acme/secret-peer\"]\ndependencyTypes: [bundledDependencies]\nlockfile: pnpm-lock.yaml\n",
        ),
        &files,
    )
    .unwrap();

    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, ".no-mistakes.yml");
    assert!(findings[0]
        .message
        .contains("unsupported dependency type 'bundledDependencies'"));
}

#[test]
fn absolute_lockfile_path_is_supported() {
    let root = fixture_root("lockfile-alias");
    let files = package_files(&root, &["package.json", "packages/app/package.json"]);
    let lockfile = root.join("pnpm-lock.yaml");
    let yaml = format!(
        "packages: [\"@acme/app\"]\nforbidden: [\"@acme/secret\"]\nlockfile: {}\n",
        lockfile.display()
    );

    let findings = check_with_files(&root, &config(&yaml), &files).unwrap();

    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, "packages/app/package.json");
}

#[test]
fn lockfile_format_requires_lockfile_and_rejects_cargo() {
    let missing_lockfile =
        config("packages: [\"@acme/app\"]\nforbidden: [\"@acme/secret\"]\nlockfileFormat: npm\n");
    assert!(
        crate::codebase::rules::forbidden_dependencies::validate::workspace_closure(
            &missing_lockfile.rules[0]
        )
        .is_err()
    );
    let with_cargo = config(
        "packages: [\"app\"]\nforbidden: [\"secret\"]\nlockfile: bun.lock\nlockfileFormat: bun\ncargo:\n  manifest: Cargo.toml\n",
    );
    assert!(
        crate::codebase::rules::forbidden_dependencies::validate::workspace_closure(
            &with_cargo.rules[0]
        )
        .is_err()
    );
    let valid = config(
        "packages: [\"@acme/app\"]\nforbidden: [\"@acme/secret\"]\nlockfile: custom.lock\nlockfileFormat: bun\n",
    );
    assert!(
        crate::codebase::rules::forbidden_dependencies::validate::workspace_closure(
            &valid.rules[0]
        )
        .is_ok()
    );
}
