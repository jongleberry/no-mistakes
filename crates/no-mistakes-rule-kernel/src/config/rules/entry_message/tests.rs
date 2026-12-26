use super::{with_message, RuleDef};

#[test]
fn message_comes_first_and_the_generated_text_stays() {
    let join = |message| with_message(message, "generated".to_owned());
    assert_eq!(join(Some("Ask billing")), "Ask billing: generated");
    assert_eq!(join(Some(" Ask billing. ")), "Ask billing. generated");
    assert_eq!(join(Some("  ")), "generated");
    assert_eq!(
        join(Some("Review\u{7f}\u{85}\u{2028}\u{2029}")),
        "Review\u{7f}\u{85}\u{2028}\u{2029}: generated"
    );
    assert_eq!(join(None), "generated");
}

#[test]
fn message_is_added_even_when_generated_text_starts_with_it() {
    assert_eq!(
        with_message(
            Some("Next.js"),
            "Next.js API/server routes are disabled".to_owned(),
        ),
        "Next.js: Next.js API/server routes are disabled"
    );
}

#[test]
fn option_messages_are_found_at_any_depth() {
    let rule: RuleDef = serde_yaml::from_str(
        "rule: example\noptions:\n  message: top\n  list:\n    - message: nested\n      messageId: no\n    - message: ' '\n  shellMessage: suffixed\n  count: 1\n",
    )
    .unwrap();
    assert_eq!(rule.option_messages(), ["top", "nested", "suffixed"]);
}
