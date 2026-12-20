use super::super::scan::check_parsed;
use super::super::RULE_ID;
use super::{compile, family_of};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde_yaml::Value;

fn parsed(source: &str, options: &str) -> Vec<RuleFinding> {
    let opts = compile(serde_yaml::from_str(options).unwrap()).unwrap();
    let value: Value = serde_yaml::from_str(source).unwrap();
    check_parsed("widgets.yml", source, &value, &opts)
}

#[test]
fn families_ignore_refs_and_reject_expressions() {
    assert_eq!(
        family_of("example/publish-widget@v1/"),
        Some("example/publish-widget".to_string())
    );
    assert_eq!(
        family_of("docker://orders:1"),
        Some("docker://orders:1".to_string())
    );
    assert_eq!(family_of(" ${{ matrix.widget }} "), None);
    assert_eq!(family_of(" @v1"), None);
}

#[test]
fn remote_families_fold_owner_and_repo_only() {
    assert_eq!(
        family_of("Example/Publish-Widget@V1"),
        Some("example/publish-widget".to_string())
    );
    assert_eq!(
        family_of("Example/Publish-Widget/Restore"),
        Some("example/publish-widget/Restore".to_string())
    );
    assert_eq!(family_of("Widget"), Some("Widget".to_string()));
    assert_eq!(
        family_of("./.github/actions/Publish-Widget"),
        Some("./.github/actions/Publish-Widget".to_string())
    );
    assert_eq!(
        family_of("/opt/actions/Publish-Widget"),
        Some("/opt/actions/Publish-Widget".to_string())
    );
    assert_eq!(
        family_of("docker://Orders:1"),
        Some("docker://Orders:1".to_string())
    );
}

#[test]
fn config_rejects_contradictions_and_non_scalars() {
    let both = r#"
actions:
  - uses: example/publish-widget
    ban: [keep-days]
    require:
      keep-days: 1
"#;
    let conflict = r#"
actions:
  - uses: example/publish-widget
    require:
      keep-days: 1
  - uses: example/publish-widget@v1
    require:
      keep-days: 2
"#;
    let nested = r#"
actions:
  - uses: example/publish-widget
    require:
      keep-days:
        days: 1
"#;
    let dynamic = "actions:\n  - uses: ${{ matrix.widget }}\n";
    let blank = "actions:\n  - uses: \"   \"\n    require:\n      keep-days: 1\n";
    let empty_key = "actions:\n  - uses: example/publish-widget\n    require:\n      \"\": 1\n";
    let ban_after_require = r#"
actions:
  - uses: example/publish-widget
    require:
      keep-days: 1
  - uses: example/publish-widget@v1
    ban: [keep-days]
"#;
    for yaml in [
        both,
        conflict,
        nested,
        dynamic,
        blank,
        empty_key,
        ban_after_require,
    ] {
        let error = compile(serde_yaml::from_str(yaml).unwrap())
            .unwrap_err()
            .to_string();
        assert!(error.contains(RULE_ID), "{error}");
    }

    let multiple = r#"
actions:
  - uses: "${{ matrix.widget }}"
  - uses: example/publish-widget
    allowedInputs: [name]
    ban: [name]
    require:
      format: json
"#;
    let error = compile(serde_yaml::from_str(multiple).unwrap())
        .unwrap_err()
        .to_string();
    let lines: Vec<_> = error.lines().collect();
    assert_eq!(lines.len(), 3, "{error}");
    let mut sorted = lines.clone();
    sorted.sort_unstable();
    assert_eq!(lines, sorted, "{error}");
    assert!(error.contains("options.actions[].uses"), "{error}");
    assert!(error.contains("options.actions[].ban"), "{error}");
    assert!(error.contains("options.actions[].require"), "{error}");
}

#[test]
fn repeated_require_and_blank_ban_entries_merge() {
    let yaml = r#"
actions:
  - uses: example/publish-widget
    ban: ["", overwrite, overwrite]
    require:
      keep-days: 1
  - uses: example/publish-widget/
    require:
      keep-days: 1
"#;
    let compiled = compile(serde_yaml::from_str(yaml).unwrap()).unwrap();
    assert_eq!(compiled.actions.len(), 1);
    let source = "jobs:\n  build:\n    steps:\n      - uses: example/publish-widget@v9\n";
    let findings = parsed(source, yaml);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0]
        .message
        .contains("without required input `keep-days`"));
}

#[test]
fn case_variants_merge_and_subpaths_stay_distinct() {
    let merged = r#"
actions:
  - uses: Example/Publish-Widget
    require:
      keep-days: 1
  - uses: example/publish-widget@v1
    require:
      keep-days: 1
"#;
    let compiled = compile(serde_yaml::from_str(merged).unwrap()).unwrap();
    assert_eq!(compiled.actions.len(), 1);
    assert_eq!(compiled.actions[0].name, "example/publish-widget");
    let conflict = r#"
actions:
  - uses: Example/Publish-Widget
    require:
      keep-days: 1
  - uses: example/publish-widget@v1
    require:
      keep-days: 2
"#;
    let error = compile(serde_yaml::from_str(conflict).unwrap())
        .unwrap_err()
        .to_string();
    assert!(error.contains("keep-days"), "{error}");
    let source = r#"
jobs:
  build:
    steps:
      - uses: example/publish-widget@v1
      - uses: example/publish-widget/restore@v1
        with:
          keep-days: 30
      - uses: Example/Publish-Widget/Restore@v1
"#;
    let options = r#"
actions:
  - uses: Example/Publish-Widget
    require:
      keep-days: 1
  - uses: example/publish-widget/Restore
    require:
      keep-days: 1
"#;
    let findings = parsed(source, options);
    assert_eq!(findings.len(), 2, "{findings:?}");
    assert!(findings.iter().any(|finding| {
        finding.message.contains("calls `example/publish-widget`")
            && !finding.message.contains("Restore")
    }));
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("example/publish-widget/Restore")));
}
