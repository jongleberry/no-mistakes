use super::*;
use std::path::PathBuf;
// Output cases moved to cli_rra_snapshot_structured_config_policy.

use std::path::Path;

fn fixture_root(name: &str) -> PathBuf {
    no_mistakes_rule_kernel::paths::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/structured-config-policy")
            .join(name),
    )
}

#[test]
fn equals_file_rejects_paths_outside_the_repository_root() {
    let root = fixture_root("nested-plugins");
    let files = vec![root.join("pkg/.oxlintrc.json")];
    let findings = fixtures::check_with_files(
        &root,
        &fixtures::config(
            r#"
policies:
  - files: ["pkg/.oxlintrc.json"]
    valueAssertions:
      - key: plugins
        kind: equals-file
        file: ../equals-file-selector/root.yml
"#,
        ),
        &files,
    )
    .unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(
        findings[0].message.contains("outside the repository root"),
        "{findings:?}"
    );

    let symlink = fixtures::check_with_files(
        &root,
        &fixtures::config(
            r#"
policies:
  - files: ["pkg/.oxlintrc.json"]
    valueAssertions:
      - key: plugins
        kind: equals-file
        file: escape-link/root.yml
"#,
        ),
        &files,
    )
    .unwrap();
    assert_eq!(symlink.len(), 1, "{symlink:?}");
    assert!(
        symlink[0].message.contains("outside the repository root"),
        "{symlink:?}"
    );
}
