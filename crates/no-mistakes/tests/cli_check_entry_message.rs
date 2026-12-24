use super::check_json_snapshot::assert_saved_fixture;
use no_mistakes::codebase::rules::{
    entry_messages::EntryMessages, rule_ids::configurable_rule_ids,
};
use no_mistakes::config::v2::NoMistakesConfig;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command;

#[test]
fn entry_message_is_shown_before_the_generated_text() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/config-v2/rule-entry-message/fixture");
    let mut cases = [
        "shared",
        "without",
        "blank",
        "advisory",
        "per-scope",
        "excluded",
        "projects",
        "overlapping",
        "one-silent",
        "disabled-entry",
        "option-message",
        "no-findings",
        "no-findings-without",
    ]
    .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))))
    .to_vec();
    // The rule's text names a placeholder until the migration file is known.
    let comments = root.join("../../../rules/postgres-required-comments");
    cases.push((
        "migration-file",
        comments.join("fixture/fail"),
        comments.join("configs/entry-message.yml"),
    ));
    assert_saved_fixture("rule_entry_message", &cases);
}

/// The baseline was written before the message was added to the generated text.
#[test]
fn entry_message_keeps_existing_baseline_entries() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-baseline/entry-message");
    let config = root.join(".no-mistakes.yml");
    assert_saved_fixture("rule_entry_message_baseline", &[("saved", root, config)]);
}

#[test]
fn every_registered_rule_shows_or_rejects_an_entry_message() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/config-v2/rule-entry-message/fixture");
    let path = root.join("every-rule.yml");
    let source = std::fs::read_to_string(&path).unwrap();
    let config: NoMistakesConfig = serde_yaml::from_str(&source).unwrap();
    let declared: BTreeSet<_> = config.rules.iter().map(|rule| rule.rule.as_str()).collect();
    let registered: BTreeSet<_> = configurable_rule_ids().collect();
    assert_eq!(
        declared, registered,
        "update the saved fixture when registering a rule"
    );

    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--lock-timeout", "0", "--jobs", "1", "check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(&path)
        .output()
        .unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    let messages = EntryMessages::new(&root, &config).unwrap();
    let mut rejected = Vec::new();
    for id in registered {
        if stderr.contains(&format!("rule `{id}` does not support `message`")) {
            rejected.push(id);
            continue;
        }
        let mut text = "generated text".to_owned();
        messages.apply(id, "web/src/orders.ts", &mut text);
        assert_eq!(text, "Entry text: generated text", "{id}");
    }
    assert_eq!(
        rejected,
        [
            "assert-no-fetch",
            "http-call-static-paths",
            "http-route-static-paths",
            "queue-dashboard-reachability",
            "route-consistency",
        ]
    );
}
