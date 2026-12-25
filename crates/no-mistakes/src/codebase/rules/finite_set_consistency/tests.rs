use super::test_support::check_prepared;
use super::*;
use crate::config::v2::{
    schema::{Project, RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::Path;

#[path = "tests/yaml_string_selector.rs"]
mod yaml_string_selector;

fn fixture_root(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/finite-set-consistency")
            .join(name),
    )
}

fn config(yaml: &str) -> NoMistakesConfig {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str(yaml).unwrap(),
        ..Default::default()
    });
    config
}

#[test]
fn compares_extracted_string_sets() {
    let root = fixture_root("fixture");
    let files = vec![
        root.join("src/routes/admin.ts"),
        root.join("src/routes/billing.ts"),
        root.join("src/routes/users.ts"),
        root.join("src/types.ts"),
        root.join("schema.sql"),
    ];
    let findings = check_prepared(
        &root,
        &config(
            r#"
sets:
  - name: routeType
    file: src/types.ts
    kind: ts-string-union
    target: RouteName
  - name: routeFiles
    kind: path-regex-capture
    pattern: '^src/routes/(?<value>[^/]+)\.ts$'
  - name: routeEnum
    file: schema.sql
    kind: sql-enum
    target: route_name
comparisons:
  - left: routeType
    right: routeFiles
  - left: routeType
    right: routeEnum
"#,
        ),
        &files,
    )
    .unwrap();

    assert_eq!(findings.len(), 3);
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("routeFiles contains `admin`")));
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("routeType contains `settings`")));
}

#[test]
fn project_scoped_set_files_resolve_against_project_root() {
    let root = fixture_root("project");
    let files = vec![
        root.join("packages/app/src/types.ts"),
        root.join("packages/app/src/routes/users.ts"),
    ];
    let mut config = config(
        r#"
sets:
  - name: routeType
    file: src/types.ts
    kind: ts-string-union
    target: RouteName
  - name: routeFiles
    kind: path-regex-capture
    pattern: '^packages/app/src/routes/(?<value>[^/]+)\.ts$'
comparisons:
  - left: routeType
    right: routeFiles
"#,
    );
    config.projects.insert(
        "app".to_string(),
        Project {
            root: Some("packages/app".to_string()),
            ..Default::default()
        },
    );
    config.rules[0].scope = None;
    config.rules[0].projects = vec!["app".to_string()];

    let findings = check_prepared(&root, &config, &files).unwrap();

    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
}

#[test]
fn project_scoped_set_files_read_each_project_root() {
    let root = fixture_root("project");
    let files = vec![
        root.join("packages/app/src/types.ts"),
        root.join("packages/app/src/routes/users.ts"),
        root.join("packages/admin/src/types.ts"),
        root.join("packages/admin/src/routes/admin.ts"),
    ];
    let mut config = config(
        r#"
sets:
  - name: routeType
    file: src/types.ts
    kind: ts-string-union
    target: RouteName
  - name: routeFiles
    kind: path-regex-capture
    pattern: '^src/routes/(?<value>[^/]+)\.ts$'
comparisons:
  - left: routeType
    right: routeFiles
"#,
    );
    config.projects.insert(
        "app".to_string(),
        Project {
            root: Some("packages/app".to_string()),
            ..Default::default()
        },
    );
    config.projects.insert(
        "admin".to_string(),
        Project {
            root: Some("packages/admin".to_string()),
            ..Default::default()
        },
    );
    config.rules[0].scope = None;
    config.rules[0].projects = vec!["app".to_string(), "admin".to_string()];

    let findings = check_prepared(&root, &config, &files).unwrap();

    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
}

#[test]
fn rejects_unknown_kinds_and_unresolved_comparison_names() {
    let root = fixture_root("fixture");
    let files = vec![root.join("src/types.ts")];
    let error = |kind: &str, right: &str| {
        let options = format!(
            r#"
sets:
  - name: known
    file: src/types.ts
    kind: {kind}
    target: RouteName
comparisons:
  - left: known
    right: {right}
"#
        );
        check_with_files(&root, &config(&options), &files)
            .unwrap_err()
            .to_string()
    };

    let kind = error("unknown-kind", "known");
    assert!(kind.contains("options.sets[0].kind"), "{kind}");
    let name = error("ts-string-union", "missing");
    assert!(name.contains("options.comparisons[0].right"), "{name}");
}
