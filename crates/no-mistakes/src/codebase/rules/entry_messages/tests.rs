use super::self_prefixed::SELF_PREFIXED_RULES;
use super::{applies_entry_message_itself, EntryMessages};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use std::path::Path;

fn config_with(rules_yaml: &str) -> NoMistakesConfig {
    let rules: Vec<RuleDef> = serde_yaml::from_str(rules_yaml).unwrap();
    NoMistakesConfig {
        rules,
        ..NoMistakesConfig::default()
    }
}

#[test]
fn self_prefixed_rules_are_strictly_sorted() {
    for pair in SELF_PREFIXED_RULES.windows(2) {
        assert!(pair[0] < pair[1], "{} >= {}", pair[0], pair[1]);
    }
    assert!(applies_entry_message_itself("workflow-topology-policy"));
    assert!(!applies_entry_message_itself("nextjs-no-api-routes"));
}

#[test]
fn applies_message_even_when_generated_text_starts_with_it() {
    let config =
        config_with("- rule: nextjs-no-api-routes\n  scope: repository\n  message: Next.js\n");
    let messages = EntryMessages::new(Path::new("."), &config).unwrap();
    let mut text = "Next.js API/server routes are disabled".to_owned();
    messages.apply("nextjs-no-api-routes", "web/pages/api/orders.ts", &mut text);
    assert_eq!(text, "Next.js: Next.js API/server routes are disabled");
}

#[test]
fn overlapping_entries_keep_all_messages_when_one_matches_text_prefix() {
    let config = config_with(
        "- rule: nextjs-no-api-routes\n  scope: repository\n  message: Next.js\n- rule: nextjs-no-api-routes\n  scope: repository\n  message: Move to backend\n",
    );
    let messages = EntryMessages::new(Path::new("."), &config).unwrap();
    let mut text = "Next.js API/server routes are disabled".to_owned();
    messages.apply("nextjs-no-api-routes", "web/pages/api/orders.ts", &mut text);
    assert_eq!(
        text,
        "Next.js: Move to backend: Next.js API/server routes are disabled"
    );
}

#[test]
fn apply_skips_rules_that_prefix_findings_themselves() {
    let config =
        config_with("- rule: workflow-topology-policy\n  scope: repository\n  message: Ask CI\n");
    let messages = EntryMessages::new(Path::new("."), &config).unwrap();
    let mut text = "Ask CI: already prefixed".to_owned();
    messages.apply(
        "workflow-topology-policy",
        ".github/workflows/ci.yml",
        &mut text,
    );
    assert_eq!(text, "Ask CI: already prefixed");
    let mut bare = "unprefixed text".to_owned();
    messages.apply_unprefixed(
        "workflow-topology-policy",
        ".github/workflows/ci.yml",
        &mut bare,
    );
    assert_eq!(bare, "Ask CI: unprefixed text");
}
