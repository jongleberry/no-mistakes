use super::is_checkout_uses;

#[test]
fn checkout_uses_parser_handles_quotes_comments_and_unversioned_refs() {
    assert!(is_checkout_uses("actions/checkout@v4"));
    assert!(is_checkout_uses("\"actions/checkout@v4\""));
    assert!(is_checkout_uses("'actions/checkout@v4'"));
    assert!(is_checkout_uses("actions/checkout@v4 # pinned"));
    assert!(is_checkout_uses("\"actions/checkout\" # comment"));
    assert!(is_checkout_uses("ACTIONS/CHECKOUT/"));
    assert!(!is_checkout_uses("\"actions/checkout#other@v4\""));
    assert!(!is_checkout_uses("actions/setup-node@v4"));
}
