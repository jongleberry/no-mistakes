use super::*;
use std::path::Path;

fn fixture_root(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/banned-paths/fixture")
            .join(name),
    )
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
