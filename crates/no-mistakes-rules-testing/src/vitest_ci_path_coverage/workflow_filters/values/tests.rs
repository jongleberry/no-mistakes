use super::*;
use crate::test_support::{test_case_path, FsSources};
use std::path::PathBuf;

fn parse_filters_value(
    root: &Path,
    rel: &str,
    job_id: &str,
    step_id: &str,
    raw_filters: &str,
    findings: &mut Vec<RuleFinding>,
) -> Option<Value> {
    parse_filters_value_with_sources(
        root,
        rel,
        job_id,
        step_id,
        raw_filters,
        &FsSources::default(),
        findings,
    )
}

fn fixture_root(name: &str) -> PathBuf {
    test_case_path("rules/vitest-ci-path-coverage").join(name)
}

#[test]
fn parse_filters_value_reports_invalid_inline_and_missing_external_files() {
    let root = fixture_root("fixture");
    let mut findings = Vec::new();

    assert!(parse_filters_value(
        &root,
        ".github/workflows/ci.yml",
        "job",
        "filter",
        "[",
        &mut findings
    )
    .is_none());
    assert!(parse_filters_value(
        &root,
        ".github/workflows/ci.yml",
        "job",
        "filter",
        ".github/missing.yml",
        &mut findings
    )
    .is_none());

    assert_eq!(findings.len(), 2);
    assert!(findings[0].message.contains("is not valid YAML"));
    assert!(findings[1].message.contains("could not be read"));
}

#[test]
fn parse_filters_value_loads_external_files_and_reports_invalid_external_yaml() {
    let root = fixture_root("malformed");
    let mut findings = Vec::new();

    let value = parse_filters_value(
        &root,
        ".github/workflows/ci.yml",
        "job",
        "filter",
        ".github/valid-filters.yml",
        &mut findings,
    )
    .unwrap();
    assert!(value.as_mapping().unwrap().contains_key("backend"));

    assert!(parse_filters_value(
        &root,
        ".github/workflows/ci.yml",
        "job",
        "filter",
        ".github/invalid-filters.yml",
        &mut findings
    )
    .is_none());

    assert_eq!(findings.len(), 1);
    assert!(findings[0]
        .message
        .contains("file `.github/invalid-filters.yml` is not valid YAML"));
}

#[test]
fn filter_predicates_recurses_through_supported_shapes() {
    let value: Value = serde_yaml::from_str(
        r#"
- "src/**/*.ts"
- added|modified:
    - "pkg/**/*.ts"
- added:
    nested: "api/**/*.ts"
- deleted:
    - "deleted/**/*.ts"
- paths:
    - "web/**/*.tsx"
- other:
    nested: "scripts/**/*.mts"
- 1
"#,
    )
    .unwrap();

    assert_eq!(
        filter_predicates(&value),
        vec![
            vec!["src/**/*.ts".to_string()],
            vec!["pkg/**/*.ts".to_string()],
        ]
    );
}

#[test]
fn change_type_list_values_stay_single_predicate_alternatives() {
    let value: Value = serde_yaml::from_str(
        r#"
added|modified:
  - "src/**"
  - "lib/**"
"#,
    )
    .unwrap();

    assert_eq!(
        filter_predicates(&value),
        vec![vec!["src/**".to_string(), "lib/**".to_string()]]
    );
}

#[test]
fn parse_filters_value_preserves_parent_segments_for_source_store() {
    use std::sync::{Arc, Mutex};

    struct RecordingSources(Mutex<Vec<PathBuf>>);

    impl RuleSources for RecordingSources {
        fn read_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>> {
            self.0.lock().unwrap().push(path.to_path_buf());
            Ok(Arc::from("backend:\n  - src/**\n"))
        }

        fn read_source_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>> {
            self.read_path(path)
        }
    }

    let root = Path::new("/repo");
    let sources = RecordingSources(Mutex::new(Vec::new()));
    let mut findings = Vec::new();
    let value = parse_filters_value_with_sources(
        root,
        ".github/workflows/ci.yml",
        "job",
        "filter",
        "shared/../filters.yml",
        &sources,
        &mut findings,
    )
    .unwrap();

    assert!(findings.is_empty());
    assert!(value.as_mapping().unwrap().contains_key("backend"));
    assert_eq!(
        sources.0.lock().unwrap().as_slice(),
        &[root.join("shared/../filters.yml")]
    );
}
