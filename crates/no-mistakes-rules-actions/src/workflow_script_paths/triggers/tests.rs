use super::parse_triggers;
use serde_yaml::Value;

#[test]
fn triggers_evaluate_paths_negations_and_paths_ignore() {
    let yaml = r#"
on:
  pull_request:
    paths:
      - 'scripts/**'
      - '!scripts/ignored/**'
      - 'scripts/ignored/keep.sh'
  push:
    paths-ignore:
      - 'scripts/**'
"#;
    let value: Value = serde_yaml::from_str(yaml).unwrap();
    let events = vec!["push".to_string(), "pull_request".to_string()];
    let parsed = parse_triggers(yaml, &value, &events);
    assert!(parsed.unanalyzable.is_empty());
    assert_eq!(parsed.filters.len(), 2);

    let pr = parsed
        .filters
        .iter()
        .find(|f| f.event == "pull_request")
        .unwrap();
    assert!(pr.covers("scripts/check.sh"));
    assert!(pr.covers("scripts/sub/check.sh"));
    assert!(!pr.covers("scripts/ignored/skip.sh"));
    assert!(pr.covers("scripts/ignored/keep.sh"));

    let push = parsed.filters.iter().find(|f| f.event == "push").unwrap();
    assert!(!push.covers("scripts/check.sh"));
    assert!(push.covers("apps/web/index.ts"));
}

#[test]
fn triggers_report_unanalyzable_shapes() {
    for bad in [
        "- not-a-mapping",
        "base: &base {}\n<<: *base\njobs: {}",
        "on: 42\njobs: {}",
        "on: [push, 12]\njobs: {}",
        "base: &base {}\non:\n  <<: *base\njobs: {}",
        "on:\n  pull_request: 42\njobs: {}",
        "on:\n  pull_request:\n    paths: ['scripts/**']\n    paths-ignore: ['docs/**']\njobs: {}",
        "on:\n  pull_request:\n    paths: 'scripts/**'\njobs: {}",
        "on:\n  pull_request:\n    paths: ['${{ inputs.glob }}']\njobs: {}",
        "on:\n  pull_request:\n    paths: ['scripts/+(a|b).sh']\njobs: {}",
        "on:\n  pull_request:\n    paths: ['scripts/check.jsx?']\njobs: {}",
        "on:\n  pull_request:\n    paths: ['scripts/check.sh+']\njobs: {}",
        "on:\n  pull_request:\n    paths: ['scripts/pre**post.sh']\njobs: {}",
        "on:\n  pull_request:\n    paths: [42]\njobs: {}",
        "on:\n  pull_request:\n    paths: ['']\njobs: {}",
        "on:\n  pull_request:\n    paths: ['[invalid']\njobs: {}",
        "base: &base {}\non:\n  pull_request:\n    <<: *base\njobs: {}",
    ] {
        let value: Value = serde_yaml::from_str(bad).unwrap();
        let events = vec!["push".to_string(), "pull_request".to_string()];
        let parsed = parse_triggers(bad, &value, &events);
        assert!(
            !parsed.unanalyzable.is_empty(),
            "expected unanalyzable trigger for:\n{bad}"
        );
    }
    for ok in [
        "name: No On\njobs: {}",
        "on: push\njobs: {}",
        "  on: push\n",
        "on:\n  pull_request:\n  # comment\n  push:\n    paths:\n      - '**foo.sh'\njobs: {}",
        "on:\n  pull_request:\n    paths: ['scripts/check.jsx[?]']\njobs: {}",
    ] {
        let value: Value = serde_yaml::from_str(ok).unwrap();
        let events = vec!["push".to_string(), "pull_request".to_string()];
        let parsed = parse_triggers(ok, &value, &events);
        assert!(
            parsed.unanalyzable.is_empty(),
            "unexpected issue for:\n{ok}"
        );
    }
}
