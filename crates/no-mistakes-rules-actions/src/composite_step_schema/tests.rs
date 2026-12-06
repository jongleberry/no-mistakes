use super::source_lines::{contains_mapping_key, starts_block_scalar};
use super::{check_source, compile_options, mapping_key_line, yaml_parse_line, Options};
use serde_yaml::Value;
use std::path::PathBuf;

fn fixture_action(scenario: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-composite-step-schema/fixture")
        .join(scenario)
        .join(".github/actions/my-action/action.yml");
    std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
}

fn check_scenario(
    scenario: &str,
    yaml: &str,
) -> Vec<no_mistakes_rule_kernel::finding::RuleFinding> {
    let opts = compile_options(serde_yaml::from_str::<Options>(yaml).unwrap());
    check_source(
        ".github/actions/my-action/action.yml",
        &fixture_action(scenario),
        &opts,
    )
}

#[test]
fn saved_fixtures_report_and_ignore_expected_composite_step_keys() {
    let fail = check_scenario("fail", "{}");
    assert_eq!(fail.len(), 1, "{fail:?}");
    assert_eq!(fail[0].target.as_deref(), Some("timeout-minutes"));

    assert!(check_scenario("pass", "{}").is_empty());
    assert!(check_scenario("description", "{}").is_empty());
    assert!(check_scenario("docker", "{}").is_empty());

    let extra = check_scenario("pass", "extraForbiddenKeys: [env]");
    assert_eq!(extra.len(), 1, "{extra:?}");
    assert_eq!(extra[0].target.as_deref(), Some("env"));

    let strict = check_scenario("pass", "allowedKeys: [name]");
    assert!(strict.len() >= 2, "{strict:?}");

    let invalid = check_scenario("invalid", "{}");
    assert_eq!(invalid.len(), 1, "{invalid:?}");
    assert!(invalid[0].message.contains("invalid YAML"), "{invalid:?}");
}

#[test]
fn mapping_key_line_falls_back_when_key_text_is_absent() {
    assert_eq!(mapping_key_line("name: none\n", "timeout-minutes", 0), 1);
    assert!(!contains_mapping_key(
        "description: mention timeout-minutes here",
        "timeout-minutes"
    ));
    assert!(contains_mapping_key(
        "      timeout-minutes: 5",
        "timeout-minutes"
    ));
    assert!(!contains_mapping_key(
        "      my-timeout-minutes: 5",
        "timeout-minutes"
    ));
    assert!(!contains_mapping_key(
        "      timeout-minutes-extra: 5",
        "timeout-minutes"
    ));
    assert!(contains_mapping_key(
        "      timeout-minutes : 5",
        "timeout-minutes"
    ));
}

#[test]
fn mapping_key_line_skips_block_scalar_bodies() {
    let source = "\
description: |
  timeout-minutes:
    documented
timeout-minutes: 5
";
    assert_eq!(mapping_key_line(source, "timeout-minutes", 0), 4);
    let folded = "\
description: >
  timeout-minutes: documented
timeout-minutes: 7
";
    assert_eq!(mapping_key_line(folded, "timeout-minutes", 0), 3);
    assert!(starts_block_scalar("description: |-"));
    assert!(starts_block_scalar("description: |+2"));
    assert!(starts_block_scalar("description: >-"));
    assert!(!starts_block_scalar("timeout-minutes: 5"));
    assert!(!starts_block_scalar("url: https://example.com"));
}

#[test]
fn yaml_parse_line_uses_location_or_defaults_to_one() {
    let located = serde_yaml::from_str::<Value>("[unclosed").unwrap_err();
    assert!(yaml_parse_line(&located) >= 1);
}

#[test]
fn comment_only_timeout_minutes_is_not_a_mapping_key() {
    assert!(!contains_mapping_key(
        "      # timeout-minutes: 5",
        "timeout-minutes"
    ));
}
