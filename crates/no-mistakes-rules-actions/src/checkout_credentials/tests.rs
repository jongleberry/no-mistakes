use super::{analyze_with_default_branch, RULE_ID};
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;

#[test]
fn rule_id_and_yaml_booleans_are_stable() {
    assert_eq!(RULE_ID, "github-actions-checkout-credentials");
    let value: serde_yaml::Value = serde_yaml::from_str(
        "on: workflow_call\nno: no\nyes: yes\noff: off\nflag: TRUE\nallow: FALSE\n",
    )
    .unwrap();
    let map = value.as_mapping().unwrap();
    let key = |name: &str| serde_yaml::Value::String(name.to_string());
    assert!(
        map.contains_key(key("on")),
        "on must stay a string key: {value:?}"
    );
    assert_eq!(map[&key("no")].as_str(), Some("no"));
    assert_eq!(map[&key("yes")].as_str(), Some("yes"));
    assert_eq!(map[&key("off")].as_str(), Some("off"));
    assert_eq!(map[&key("flag")].as_bool(), Some(true));
    assert_eq!(map[&key("allow")].as_bool(), Some(false));
}

#[test]
fn non_workflow_and_invalid_yaml_routes_through_analyzer() {
    assert!(analyze_with_default_branch(
        "README.md",
        "uses: actions/checkout@v4\n",
        false,
        Unanalyzable::Ignore,
        None,
    )
    .findings
    .is_empty());
    assert!(analyze_with_default_branch(
        ".github/actions/local/action.yml",
        "on: [:",
        false,
        Unanalyzable::Report,
        None,
    )
    .findings
    .is_empty());
    assert!(
        analyze_with_default_branch(
            ".github/actions/local/action.yml",
            "permissions:\n  contents: write\non: workflow_call\nruns:\n  using: composite\n  steps:\n    - uses: actions/checkout@v4\n",
            false,
            Unanalyzable::Report,
            None,
        )
        .findings
        .is_empty()
    );
    let invalid = analyze_with_default_branch(
        ".github/workflows/ci.yml",
        "on: [:",
        false,
        Unanalyzable::Report,
        None,
    );
    assert_eq!(invalid.findings.len(), 1);
    assert!(invalid.findings[0].message.contains("invalid YAML"));
}
