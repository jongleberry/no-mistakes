use super::check_json_snapshot::{assert_saved_fixture, rules_path};

const RULE: &str = "markdown-child-links";

#[test]
fn markdown_child_links_json_matches_snapshot() {
    let whole_file = rules_path(RULE, "configs", "whole-file.yml");
    let any_link = rules_path(RULE, "configs", "any-link.yml");
    let canonical = rules_path(RULE, "configs", "canonical-html.yml");
    assert_saved_fixture(
        "markdown_child_links",
        &[
            (
                "missing_whole_file",
                rules_path(RULE, "fixture", "fail"),
                whole_file.clone(),
            ),
            (
                "linked_whole_file",
                rules_path(RULE, "fixture", "pass"),
                whole_file.clone(),
            ),
            (
                "fragment_ignored",
                rules_path(RULE, "fixture", "fragment"),
                whole_file.clone(),
            ),
            (
                "fragment_and_whole_file",
                rules_path(RULE, "fixture", "fragment-and-whole"),
                whole_file,
            ),
            (
                "fragment_default_off",
                rules_path(RULE, "fixture", "fragment"),
                rules_path(RULE, "configs", "default.yml"),
            ),
            (
                "fragment_counts",
                rules_path(RULE, "fixture", "fragment"),
                any_link.clone(),
            ),
            (
                "missing_markdown_link",
                rules_path(RULE, "fixture", "fail"),
                any_link,
            ),
            (
                "canonical_html_whole_file",
                rules_path(RULE, "fixture", "canonical-html-pass"),
                canonical.clone(),
            ),
            (
                "canonical_html_fragment",
                rules_path(RULE, "fixture", "canonical-html-fragment"),
                canonical,
            ),
            (
                "nested_parent_missing",
                rules_path(RULE, "fixture", "nested-parents-fail"),
                rules_path(RULE, "configs", "nested-parents.yml"),
            ),
            (
                "nested_parent_linked",
                rules_path(RULE, "fixture", "nested-parents-pass"),
                rules_path(RULE, "configs", "nested-parents.yml"),
            ),
            (
                "folder_links",
                rules_path(RULE, "fixture", "folder-links-pass"),
                rules_path(RULE, "configs", "nested-parents.yml"),
            ),
            (
                "folder_link_opens_index_only",
                rules_path(RULE, "fixture", "folder-links-fail"),
                rules_path(RULE, "configs", "every-page-parent.yml"),
            ),
        ],
    );
}
