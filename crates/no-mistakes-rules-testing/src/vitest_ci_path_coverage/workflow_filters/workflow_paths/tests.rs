use super::super::tests::{extract_filters_from_workflow, fixture_root};
use super::{workflow_path_filters, workflow_starts, WorkflowPathFilters};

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
}

#[test]
fn limits_name_the_event_option_that_sets_them() {
    let workflow = serde_yaml::from_str(
        "on: {pull_request_target: {paths: [docs/**]}, push: {paths-ignore: [src/**]}}",
    )
    .unwrap();

    let WorkflowPathFilters::Restricted {
        predicates: limits,
        invalid_globs,
    } = workflow_path_filters(&workflow)
    else {
        panic!("both events have a path limit");
    };

    assert!(invalid_globs.is_empty());
    let options = limits.iter().map(|limit| limit.option.as_str());
    assert_eq!(
        options.collect::<Vec<_>>(),
        ["on.pull_request_target.paths", "on.push.paths-ignore"]
    );
}

#[test]
fn invalid_event_path_globs_are_reported_instead_of_unrestricted() {
    let workflow = serde_yaml::from_str(
        "on: {pull_request: {paths: ['[billing/**']}, push: {paths-ignore: ['[src/**']}}",
    )
    .unwrap();

    let WorkflowPathFilters::Restricted {
        predicates,
        invalid_globs,
    } = workflow_path_filters(&workflow)
    else {
        panic!("invalid globs must not become unrestricted");
    };

    assert!(predicates.is_empty());
    let options: Vec<_> = invalid_globs
        .iter()
        .map(|glob| glob.option.as_str())
        .collect();
    assert_eq!(options, ["on.pull_request.paths", "on.push.paths-ignore"]);
}

#[test]
fn starts_tell_calls_from_other_events() {
    for (source, by_call, by_event) in [
        ("on: workflow_call", true, false),
        ("on: [workflow_call, workflow_dispatch]", true, true),
        ("on: {workflow_call: {}, schedule: []}", true, true),
        ("on: pull_request", false, true),
        ("on: 1", false, true),
        ("name: No events", false, true),
    ] {
        let starts = workflow_starts(&serde_yaml::from_str(source).unwrap());
        assert_eq!(
            (starts.by_call, starts.by_event),
            (by_call, by_event),
            "{source}"
        );
    }
}
