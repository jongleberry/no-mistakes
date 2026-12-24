use super::super::tests::{extract_filters_from_workflow, fixture_root};
use super::workflow_path_filters;

#[test]
fn workflow_level_paths_must_allow_the_changed_source_path() {
    let root = fixture_root("fixture");
    let source = r#"
on:
  pull_request:
    paths:
      - "docs/**"
jobs:
  detect:
    runs-on: ubuntu-latest
    steps:
      - id: selected
        uses: dorny/paths-filter@v3
        with:
          filters: |
            backend:
              - "src/**"
"#;

    let (filters, findings) =
        extract_filters_from_workflow(&root, ".github/workflows/ci.yml", source, &[]);

    assert!(findings.is_empty());
    assert_eq!(filters.len(), 1);
    assert!(!filters[0].workflow_allows("src/index.ts"));
    assert!(filters[0].workflow_allows("docs/readme.md"));
}

#[test]
fn workflow_level_paths_ignore_rejects_ignored_source_paths() {
    let root = fixture_root("fixture");
    let source = r#"
on:
  pull_request:
    paths-ignore:
      - "src/**"
jobs:
  detect:
    runs-on: ubuntu-latest
    steps:
      - id: selected
        uses: dorny/paths-filter@v3
        with:
          filters: |
            backend:
              - "src/**"
"#;

    let (filters, findings) =
        extract_filters_from_workflow(&root, ".github/workflows/ci.yml", source, &[]);

    assert!(findings.is_empty());
    assert_eq!(filters.len(), 1);
    assert!(!filters[0].workflow_allows("src/index.ts"));
    assert!(filters[0].workflow_allows("docs/readme.md"));
}

#[test]
fn workflow_level_filters_reject_non_file_triggered_workflows() {
    let root = fixture_root("fixture");
    let source = r#"
on:
  workflow_dispatch:
jobs:
  detect:
    runs-on: ubuntu-latest
    steps:
      - id: selected
        uses: dorny/paths-filter@v3
        with:
          filters: |
            backend:
              - "src/**"
"#;

    let (filters, findings) =
        extract_filters_from_workflow(&root, ".github/workflows/ci.yml", source, &[]);

    assert!(findings.is_empty());
    assert_eq!(filters.len(), 1);
    assert!(!filters[0].workflow_allows("src/index.ts"));
}

#[test]
fn workflow_level_filters_reject_invalid_trigger_shapes() {
    let root = fixture_root("fixture");
    let source = r#"
on: 1
jobs:
  detect:
    runs-on: ubuntu-latest
    steps:
      - id: selected
        uses: dorny/paths-filter@v3
        with:
          filters: |
            backend:
              - "src/**"
"#;

    let (filters, findings) =
        extract_filters_from_workflow(&root, ".github/workflows/ci.yml", source, &[]);

    assert!(findings.is_empty());
    assert_eq!(filters.len(), 1);
    assert!(!filters[0].workflow_allows("src/index.ts"));
}

#[test]
fn workflow_level_filters_reject_tag_only_push_triggers() {
    let root = fixture_root("fixture");
    let source = r#"
on:
  push:
    tags:
      - "v*"
jobs:
  detect:
    runs-on: ubuntu-latest
    steps:
      - id: selected
        uses: dorny/paths-filter@v3
        with:
          filters: |
            backend:
              - "src/**"
"#;

    let (filters, findings) =
        extract_filters_from_workflow(&root, ".github/workflows/ci.yml", source, &[]);

    assert!(findings.is_empty());
    assert_eq!(filters.len(), 1);
    assert!(!filters[0].workflow_allows("src/index.ts"));
}

#[test]
fn workflow_level_filters_allow_branch_push_without_path_filters() {
    let root = fixture_root("fixture");
    let source = r#"
on:
  push:
    branches:
      - main
jobs:
  detect:
    runs-on: ubuntu-latest
    steps:
      - id: selected
        uses: dorny/paths-filter@v3
        with:
          filters: |
            backend:
              - "src/**"
"#;

    let (filters, findings) =
        extract_filters_from_workflow(&root, ".github/workflows/ci.yml", source, &[]);

    assert!(findings.is_empty());
    assert_eq!(filters.len(), 1);
    assert!(filters[0].workflow_allows("src/index.ts"));
    let parsed: serde_yaml::Value = serde_yaml::from_str(source).unwrap();
    assert!(workflow_path_filters("ci.yml", &parsed).allows("src/index.ts"));
}

#[test]
fn workflow_level_filters_allow_empty_path_lists_as_unrestricted() {
    let root = fixture_root("fixture");
    let source = r#"
on:
  pull_request:
    paths: []
jobs:
  detect:
    runs-on: ubuntu-latest
    steps:
      - id: selected
        uses: dorny/paths-filter@v3
        with:
          filters: |
            backend:
              - "src/**"
"#;

    let (filters, findings) =
        extract_filters_from_workflow(&root, ".github/workflows/ci.yml", source, &[]);

    assert!(findings.is_empty());
    assert_eq!(filters.len(), 1);
    assert!(filters[0].workflow_allows("src/index.ts"));
    let parsed: serde_yaml::Value = serde_yaml::from_str(source).unwrap();
    assert!(workflow_path_filters("ci.yml", &parsed).allows("src/index.ts"));
}

#[test]
fn workflow_level_filters_allow_scalar_file_triggers() {
    let root = fixture_root("fixture");
    let source = r#"
on: pull_request
jobs:
  detect:
    runs-on: ubuntu-latest
    steps:
      - id: selected
        uses: dorny/paths-filter@v3
        with:
          filters: |
            backend:
              - "src/**"
"#;

    let (filters, findings) =
        extract_filters_from_workflow(&root, ".github/workflows/ci.yml", source, &[]);

    assert!(findings.is_empty());
    assert_eq!(filters.len(), 1);
    assert!(filters[0].workflow_allows("src/index.ts"));
    let parsed: serde_yaml::Value = serde_yaml::from_str(source).unwrap();
    assert!(workflow_path_filters("ci.yml", &parsed).allows("src/index.ts"));
}

#[test]
fn workflow_level_filters_allow_sequence_file_triggers() {
    let root = fixture_root("fixture");
    let source = r#"
on:
  - pull_request
jobs:
  detect:
    runs-on: ubuntu-latest
    steps:
      - id: selected
        uses: dorny/paths-filter@v3
        with:
          filters: |
            backend:
              - "src/**"
"#;

    let (filters, findings) =
        extract_filters_from_workflow(&root, ".github/workflows/ci.yml", source, &[]);

    assert!(findings.is_empty());
    assert_eq!(filters.len(), 1);
    assert!(filters[0].workflow_allows("src/index.ts"));
    let parsed: serde_yaml::Value = serde_yaml::from_str(source).unwrap();
    assert!(workflow_path_filters("ci.yml", &parsed).allows("src/index.ts"));
}

#[test]
fn workflow_level_filters_keep_unrestricted_file_triggers() {
    let root = fixture_root("fixture");
    let source = r#"
on:
  pull_request:
  push:
    paths:
      - "docs/**"
jobs:
  detect:
    runs-on: ubuntu-latest
    steps:
      - id: selected
        uses: dorny/paths-filter@v3
        with:
          filters: |
            backend:
              - "src/**"
"#;

    let (filters, findings) =
        extract_filters_from_workflow(&root, ".github/workflows/ci.yml", source, &[]);

    assert!(findings.is_empty());
    assert_eq!(filters.len(), 1);
    assert!(filters[0].workflow_allows("src/index.ts"));
    let parsed: serde_yaml::Value = serde_yaml::from_str(source).unwrap();
    assert!(workflow_path_filters("ci.yml", &parsed).allows("src/index.ts"));
}
