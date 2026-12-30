use super::test_support::{config, fixture_root, package_files};
use super::*;

#[test]
fn manifest_dependency_types_reject_unknown_dependency_type() {
    let root = fixture_root("direct-external");
    let files = package_files(
        &root,
        &[
            "package.json",
            "packages/app/package.json",
            "packages/domain/package.json",
        ],
    );

    let findings = check_with_files(
        &root,
        &config(
            "packages: [\"@acme/app\"]\nforbidden: [\"@acme/secret\"]\ndependencyTypes: [dependency]\n",
        ),
        &files,
    )
    .unwrap();

    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, ".no-mistakes.yml");
    assert!(findings[0]
        .message
        .contains("unsupported dependency type 'dependency'"));
}
