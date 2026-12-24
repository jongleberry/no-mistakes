use crate::codebase::rules::rule_ids::configurable_rule_ids;

use super::{applies, newly_named, FIRST_CONTENT_LINE, NEWLY_NAMED, OTHERS};

#[test]
fn listed_rules_exist_and_report_whole_files_only_on_line_one() {
    for rule in NEWLY_NAMED.iter().chain(OTHERS) {
        assert!(
            configurable_rule_ids().any(|known| known == *rule),
            "{rule}"
        );
        assert!(applies(rule, Some(1), Some("subject")), "{rule}");
        assert!(!applies(rule, Some(2), Some("subject")), "{rule}");
        assert!(!applies(rule, None, Some("subject")), "{rule}");
    }
    assert!(!applies("rust-no-inline-tests", Some(1), None));
}

#[test]
fn a_missing_child_link_is_about_the_file_on_any_line() {
    assert!(configurable_rule_ids().any(|known| known == FIRST_CONTENT_LINE));
    assert!(applies(FIRST_CONTENT_LINE, Some(1), Some("child.md")));
    assert!(applies(FIRST_CONTENT_LINE, Some(5), Some("child.md")));
    assert!(!applies(FIRST_CONTENT_LINE, None, Some("child.md")));
}

#[test]
fn a_banned_pattern_match_keeps_its_line() {
    assert!(applies(
        "doc-consistency",
        Some(1),
        Some("banned-substring:old-host")
    ));
    assert!(!applies("doc-consistency", Some(1), None));
}

#[test]
fn parse_failures_were_always_named() {
    assert!(newly_named("package-json-registry-only", Some("left")));
    assert!(!newly_named(
        "package-json-registry-only",
        Some("unanalyzable")
    ));
    assert!(!newly_named("banned-paths", Some("dist")));
}
