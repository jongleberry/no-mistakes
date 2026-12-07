use super::super::policy::compile;
use super::check_parsed;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde_yaml::Value;

const POLICY: &str = r#"
actions:
  - uses: example/publish-widget@v1
    require:
      keep-days: 1
      replace: true
"#;

fn parsed(source: &str, options: &str) -> Vec<RuleFinding> {
    let opts = compile(serde_yaml::from_str(options).unwrap()).unwrap();
    let value: Value = serde_yaml::from_str(source).unwrap();
    check_parsed("widgets.yml", source, &value, &opts)
}

fn messages(source: &str) -> Vec<String> {
    parsed(source, POLICY)
        .into_iter()
        .map(|finding| finding.message)
        .collect()
}

fn misses_required(source: &str, key: &str) -> bool {
    messages(source)
        .iter()
        .any(|message| message.contains(&format!("without required input `{key}`")))
}

#[test]
fn non_literal_inputs_and_unstructured_steps_are_judged() {
    let source = r#"
jobs:
  build:
    steps:
      - uses: example/publish-widget@v1
        with:
          keep-days: [1]
          replace: true
      - not-a-step
  other: plain
"#;
    let findings = parsed(source, POLICY);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0].message.contains("non-literal"), "{findings:?}");
}

#[test]
fn null_blank_and_unstructured_workflow_shapes_stay_precise() {
    let options = r#"
actions:
  - uses: example/publish-widget
    require:
      keep-days: ""
      replace: true
  - uses: example/ship-items
    ban: [overwrite]
"#;
    let source = r#"
jobs:
  1:
    steps:
      - uses: example/publish-widget@v1
        with:
          keep-days: 9
          replace: false
  build:
    runs-on: ubuntu-latest
  pack:
    steps:
      - run: echo items
      - name: "   "
        id: widget-step
        uses: example/publish-widget@v1
        with: "nope"
      - id: ship-step
        uses: example/ship-items@v1
        with:
          overwrite: null
          name: items
      - uses: example/publish-widget@v1
        with:
          keep-days:
            - 1
          replace: true
"#;
    let findings = parsed(source, options);
    assert_eq!(findings.len(), 3, "{findings:?}");
    assert!(findings.iter().any(|finding| {
        finding.message.contains("widget-step") && finding.message.contains("to \"\"")
    }));
    assert!(findings.iter().any(|finding| {
        finding.message.contains("widget-step") && finding.message.contains("replace")
    }));
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("non-literal")));
    assert!(findings
        .iter()
        .all(|finding| !finding.message.contains("overwrite")));
}

#[test]
fn expression_text_mismatches_a_required_scalar() {
    let source = r#"
jobs:
  build:
    steps:
      - uses: example/publish-widget@v1
        with:
          keep-days: ${{ inputs.days }}
          replace: true
      - uses: ${{ matrix.widget }}
        with:
          keep-days: 30
          replace: false
"#;
    let findings = parsed(source, POLICY);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0].message.contains("${{ inputs.days }}"));
}

#[test]
fn composite_steps_report_on_the_step_label() {
    let source = r#"
runs:
  using: composite
  steps:
    - nope
    - run: echo widgets
    - name: publish widgets
      uses: example/publish-widget@v1
      with:
        keep-days: 30
        replace: true
"#;
    let findings = parsed(source, POLICY);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0]
        .message
        .contains("composite step \"publish widgets\""));
    assert_eq!(findings[0].target.as_deref(), Some("publish widgets"));
    assert_eq!(findings[0].line, 10);
    for source in [
        "runs:\n  using: node20\n  main: index.js\n",
        "runs:\n  using: composite\n",
        "runs:\n  using: composite\n  steps: nope\n",
    ] {
        assert!(parsed(source, POLICY).is_empty(), "{source}");
    }
}

#[test]
fn reusable_calls_and_nested_steps_are_both_judged() {
    let options = r#"
actions:
  - uses: example/publish-widget
    require:
      keep-days: 1
      replace: true
  - uses: example/ship-items
    ban: [overwrite]
"#;
    let source = r#"
jobs:
  publish:
    uses: example/publish-widget@v1
    with:
      keep-days: 30
      replace: true
    steps:
      - name: ship items
        uses: example/ship-items@v1
        with:
          overwrite: true
"#;
    let findings = parsed(source, options);
    assert_eq!(findings.len(), 2, "{findings:?}");
    assert!(findings.iter().any(|finding| {
        finding.line == 6
            && finding.target.as_deref() == Some("publish")
            && finding.message.contains("job \"publish\" calls")
            && !finding.message.contains("step")
    }));
    assert!(findings.iter().any(|finding| {
        finding.message.contains("step \"ship items\"") && finding.message.contains("overwrite")
    }));
}

#[test]
fn merge_keys_do_not_supply_with_inputs() {
    let supplied = r#"
jobs:
  build:
    steps:
      - uses: example/publish-widget@v1
        with:
          <<:
            keep-days: 1
            replace: true
"#;
    let value: Value = serde_yaml::from_str(supplied).unwrap();
    let with = value
        .get("jobs")
        .and_then(|jobs| jobs.get("build"))
        .and_then(|job| job.get("steps"))
        .and_then(Value::as_sequence)
        .and_then(|steps| steps.first())
        .and_then(|step| step.get("with"))
        .and_then(Value::as_mapping)
        .unwrap();
    assert!(with.get(Value::String("<<".to_string())).is_some());
    assert!(with.get(Value::String("keep-days".to_string())).is_none());
    let supplied_findings = parsed(supplied, POLICY);
    assert!(misses_required(supplied, "keep-days"));
    assert!(misses_required(supplied, "replace"));
    assert!(supplied_findings.iter().all(|finding| finding.line == 5));
    let overridden = r#"
jobs:
  build:
    steps:
      - uses: example/publish-widget@v1
        with:
          <<:
            keep-days: 1
            replace: true
          keep-days: 30
"#;
    let findings = parsed(overridden, POLICY);
    assert!(findings
        .iter()
        .any(|finding| { finding.line == 10 && finding.message.contains("30") }));
    assert!(findings.iter().any(|finding| {
        finding.line == 5 && finding.message.contains("without required input `replace`")
    }));
    let sequence = r#"
jobs:
  build:
    steps:
      - uses: example/publish-widget@v1
        with:
          <<:
            - keep-days: 1
              replace: true
            - keep-days: 30
              replace: false
"#;
    assert!(misses_required(sequence, "keep-days"));
    assert!(misses_required(sequence, "replace"));
    assert!(messages(sequence)
        .iter()
        .all(|message| !message.contains("30") && !message.contains("false")));
    let nested = r#"
jobs:
  build:
    steps:
      - uses: example/publish-widget@v1
        with:
          <<:
            <<:
              keep-days: 1
              replace: true
"#;
    assert!(misses_required(nested, "keep-days"));
    assert!(misses_required(nested, "replace"));
    let scalar = r#"
jobs:
  build:
    steps:
      - uses: example/publish-widget@v1
        with:
          <<: 1
"#;
    assert!(misses_required(scalar, "keep-days"));
    let nulled = r#"
jobs:
  build:
    steps:
      - uses: example/publish-widget@v1
        with:
          <<:
            keep-days: 1
            replace: true
          keep-days:
"#;
    assert!(misses_required(nulled, "keep-days"));
    assert!(misses_required(nulled, "replace"));
    let alias = r#"
jobs:
  build:
    steps:
      - uses: example/publish-widget@v1
        with: &base
          keep-days: 1
          replace: true
      - uses: example/publish-widget@v1
        with: *base
"#;
    assert!(parsed(alias, POLICY).is_empty(), "{alias}");
}

#[test]
fn banned_input_under_a_merge_key_stays_silent() {
    let options = r#"
actions:
  - uses: example/ship-items
    ban: [overwrite]
"#;
    let source = r#"
jobs:
  build:
    steps:
      - uses: example/ship-items@v1
        with:
          <<:
            overwrite: true
"#;
    assert!(parsed(source, options).is_empty(), "{source}");
}

#[test]
fn job_level_merge_keys_use_the_job_with_mapping() {
    let source = r#"
jobs:
  publish:
    steps:
      - uses: example/checkout-orders@v1
        with:
          keep-days: 9
    uses: example/publish-widget@v1
    with:
      <<:
        keep-days: 1
        replace: true
      keep-days: 30
"#;
    let findings = parsed(source, POLICY);
    assert!(findings.iter().any(|finding| {
        finding.line == 13
            && finding.message.contains("job \"publish\" calls")
            && finding.message.contains("30")
    }));
    assert!(findings.iter().any(|finding| {
        finding.line == 8 && finding.message.contains("without required input `replace`")
    }));
    assert!(findings
        .iter()
        .all(|finding| !finding.message.contains('9')));
}
