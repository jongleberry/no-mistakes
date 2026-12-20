fn texts(index: usize) -> Vec<String> {
    super::fixture::texts("query.ts", index)
}

#[test]
fn record_and_helper_keep_the_argument_choice() {
    assert_eq!(
        texts(0),
        [
            "DELETE FROM users WHERE user_id = $1",
            "DELETE FROM posts WHERE post_id = $1"
        ]
    );
}

#[test]
fn two_helpers_keep_the_same_argument_choice() {
    assert_eq!(
        texts(1),
        [
            "DELETE FROM users WHERE user_id = $1",
            "DELETE FROM posts WHERE post_id = $1"
        ]
    );
}

fn stays_unresolved(needle: &str) {
    let call = super::fixture::call_containing("query.ts", needle);
    assert!(call.variants.is_empty(), "{needle} {call:#?}");
    assert!(call.is_unanalyzable(), "{needle} {call:#?}");
}

#[test]
fn transformed_argument_stays_unresolved() {
    stays_unresolved("kind === \"user\"");
}

#[test]
fn reassigned_argument_stays_unresolved() {
    stays_unresolved("column(k)}");
}

#[test]
fn unmatched_literal_does_not_clear_the_statement() {
    stays_unresolved("column(\"missing\")");
}

#[test]
fn trimmed_argument_stays_unresolved() {
    stays_unresolved("kind.trim()");
}

#[test]
fn template_argument_stays_unresolved() {
    stays_unresolved("`${kind}`");
}

#[test]
fn empty_guard_does_not_clear_the_statement() {
    stays_unresolved("admitNone(kind)");
}

#[test]
fn type_assertion_keeps_the_argument_choice() {
    let mut values = super::fixture::texts_containing("query.ts", "kind as Key");
    values.sort();
    assert_eq!(
        values,
        [
            "DELETE FROM posts WHERE post_id = $1",
            "DELETE FROM users WHERE user_id = $1"
        ]
    );
}

#[test]
fn distinct_parameters_keep_the_cross_pairs() {
    let mut values = texts(2);
    values.sort();
    assert_eq!(
        values,
        [
            "DELETE FROM posts WHERE post_id = $1",
            "DELETE FROM posts WHERE user_id = $1",
            "DELETE FROM users WHERE post_id = $1",
            "DELETE FROM users WHERE user_id = $1"
        ]
    );
}

#[test]
fn named_find_key_excludes_unreachable_locks() {
    assert_eq!(
        super::fixture::texts("named-find.ts", 0),
        ["SELECT a_id FROM a_votes FOR UPDATE"]
    );
}

#[test]
fn unsupported_find_predicates_do_not_prove_a_lock_target() {
    let call = super::fixture::call("unsupported-find.ts", 0);
    assert!(call.variants.is_empty(), "{call:#?}");
    assert!(call.is_unanalyzable(), "{call:#?}");
}

#[test]
fn key_exits_preserve_pairs_after_find() {
    assert_eq!(
        super::fixture::texts("key-exits.ts", 0),
        [
            "SELECT a_id FROM a_votes FOR UPDATE",
            "SELECT c_id FROM c_votes FOR UPDATE"
        ]
    );
}

#[test]
fn key_exits_preserve_pairs_between_finds() {
    assert_eq!(
        super::fixture::texts("key-exits.ts", 1),
        [
            "SELECT a_id FROM a_votes FOR UPDATE",
            "SELECT c_id FROM c_votes FOR UPDATE"
        ]
    );
}

#[test]
fn key_exits_preserve_union_guard_between_finds() {
    assert_eq!(
        super::fixture::texts("key-exits.ts", 2),
        [
            "SELECT id FROM a_votes FOR UPDATE",
            "SELECT id FROM c_votes FOR UPDATE"
        ]
    );
}

#[test]
fn key_exits_preserve_union_exclusion_between_finds() {
    assert_eq!(
        super::fixture::texts("key-exits.ts", 3),
        [
            "SELECT id FROM a_votes FOR UPDATE",
            "SELECT id FROM c_votes FOR UPDATE"
        ]
    );
}

#[test]
fn key_exits_use_each_domains_field_between_finds() {
    assert_eq!(
        super::fixture::texts("key-exits.ts", 4),
        [
            "SELECT id FROM a_votes FOR UPDATE",
            "SELECT id FROM c_votes FOR UPDATE"
        ]
    );
}

#[test]
fn deferred_import_members_follow_one_decision() {
    use crate::embedded::{extract_embedded_sql_from_source, EmbeddedSqlOptions, ImportedLiterals};
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/imported-element-type/imported-filter.mts");
    let source = std::fs::read_to_string(&path).unwrap();
    let mut facts = extract_embedded_sql_from_source(
        &path,
        &source,
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    );
    let demand = facts.pending_relative.imports.unwrap();
    let mut values = ImportedLiterals::default();
    values.insert(
        &demand.requests[0],
        vec![
            "alpha_rows".into(),
            "skipped_rows".into(),
            "beta_rows".into(),
        ],
    );
    let call = &mut facts.calls[0];
    call.resolve_imports(&values);
    assert_eq!(call.variants.len(), 2);
    assert!(call.variants[0].sql_text.contains("deleted_at"));
    assert!(!call.variants[1].sql_text.contains("deleted_at"));
}
