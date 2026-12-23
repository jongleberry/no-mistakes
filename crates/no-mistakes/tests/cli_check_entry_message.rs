use super::check_json_snapshot::assert_saved_fixture;
use std::path::PathBuf;

#[test]
fn entry_message_is_shown_before_the_generated_text() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/config-v2/rule-entry-message/fixture");
    let cases = [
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
    .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    assert_saved_fixture("rule_entry_message", &cases);
}
