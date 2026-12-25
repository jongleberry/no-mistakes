use crate::check_json_snapshot::{assert_saved_fixture, rules_path};

fn assert_case(case: &str) {
    let root = rules_path("disable-directive-comments", "fixture", case);
    let config = root.join(".no-mistakes.yml");
    assert_saved_fixture(
        &format!("disable-directive-comments-{case}"),
        &[(case, root, config)],
    );
}

#[test]
fn ordinary_code_before_a_directive_does_not_change_it() {
    assert_case("ordinary-code");
}

#[test]
fn a_directive_that_cannot_work_where_it_stands_is_reported() {
    assert_case("placement");
}

#[test]
fn eslint_plugin_rules_are_left_to_eslint() {
    assert_case("eslint-plugin");
}

#[test]
fn misplaced_directives_follow_the_scope_of_the_rule() {
    assert_case("scope");
}

#[test]
fn files_without_a_usable_grammar_keep_the_line_scanner() {
    assert_case("unparsed");
}

#[test]
fn a_directive_on_the_call_line_covers_a_multi_line_query() {
    assert_case("multi-line-query");
}

/// `test-no-duplicate-bodies` numbers lines by JavaScript's own line breaks, but it
/// reads and reports the same comments as every other rule.
#[test]
fn duplicate_body_comments_work_and_are_reported_like_the_others() {
    assert_case("duplicate-bodies");
}

/// A suppressed export must not make the export of another file a duplicate.
#[test]
fn unique_exports_reads_the_same_comments_as_the_audit() {
    assert_case("unique-exports");
}

/// `check` counts the queries that it cannot judge, without the suppressed ones.
#[test]
fn a_suppressed_query_is_not_counted_as_unproven() {
    assert_case("unproven-query");
}

/// Rust block comments suppress `duplication` only.
#[test]
fn a_rust_block_comment_for_another_rule_is_reported() {
    assert_case("rust-blocks");
}
