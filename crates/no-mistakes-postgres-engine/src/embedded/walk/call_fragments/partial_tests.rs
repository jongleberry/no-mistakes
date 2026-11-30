use crate::embedded::{extract_embedded_sql_from_source, EmbeddedSqlOptions};
use std::path::Path;

#[test]
fn fragment_builder_provenance_covers_closed_appends_and_opaque_parts() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-explicit-columns/fixture/fragment-review/src/cases.ts",
    );
    let source = std::fs::read_to_string(&path).unwrap();
    let file = extract_embedded_sql_from_source(
        &path,
        &source,
        &EmbeddedSqlOptions::configured("@example/db", &["query".into()]),
    );
    let fragments: Vec<_> = file
        .call_fragments
        .values()
        .flatten()
        .chain(&file.param_append_fragments)
        .collect();

    let return_contexts = fragments
        .iter()
        .filter(|fragment| fragment.sql.trim() == "SET status = 'archived' RETURNING *")
        .filter_map(|fragment| fragment.context_sql.as_deref())
        .collect::<Vec<_>>();
    assert_eq!(
        return_contexts
            .iter()
            .filter(|context| **context == "UPDATE entries")
            .count(),
        2
    );
    assert_eq!(
        return_contexts
            .iter()
            .filter(|context| **context == "UPDATE ")
            .count(),
        2
    );
    for sql in [
        "RETURNING *",
        "RETURNING * /* fluent */",
        "RETURNING * /* initializer overflow */",
    ] {
        let wildcard_fragments: Vec<_> = fragments
            .iter()
            .filter(|fragment| fragment.sql.trim() == sql)
            .collect();
        assert!(!wildcard_fragments.is_empty(), "{sql}: {fragments:?}");
        assert!(
            wildcard_fragments
                .iter()
                .all(|fragment| fragment.context_sql.is_none()),
            "{sql}: {wildcard_fragments:?}"
        );
    }

    for (suffix, expected_context) in [
        (
            "RETURNING * /* quoted relation */",
            r#"UPDATE "entries" SET status ="#,
        ),
        (
            "RETURNING * /* quoted value */",
            r#"UPDATE "entries" SET status = "status""#,
        ),
    ] {
        assert!(
            fragments.iter().any(|fragment| {
                fragment.sql.trim() == suffix
                    && fragment.context_sql.as_deref().map(str::trim_end) == Some(expected_context)
            }),
            "{suffix}: {fragments:?}"
        );
    }

    let mut sibling_contexts: Vec<_> = fragments
        .iter()
        .filter(|fragment| fragment.sql.trim() == "RETURNING * /* sibling table */")
        .filter_map(|fragment| fragment.context_sql.as_deref())
        .collect();
    sibling_contexts.sort_unstable();
    sibling_contexts.dedup();
    assert_eq!(
        sibling_contexts,
        [
            "DELETE FROM ",
            "DELETE FROM entries",
            "DELETE FROM narrow_tags"
        ]
    );

    let mut mixed_contexts: Vec<_> = fragments
        .iter()
        .filter(|fragment| fragment.sql.trim() == "RETURNING * /* mixed prefixes */")
        .filter_map(|fragment| fragment.context_sql.as_deref())
        .collect();
    mixed_contexts.sort_unstable();
    mixed_contexts.dedup();
    assert_eq!(
        mixed_contexts,
        ["DELETE FROM entries", "DELETE FROM narrow_tagsentries"]
    );

    assert!(fragments
        .iter()
        .any(|fragment| fragment.sql.len() > 4096 && fragment.sql.ends_with("narrow_tagsentries")));
    let long_contexts: Vec<_> = fragments
        .iter()
        .filter(|fragment| fragment.sql.trim() == "RETURNING * /* over-budget alternatives */")
        .filter_map(|fragment| fragment.context_sql.as_deref())
        .collect();
    assert!(!long_contexts.is_empty());
    assert!(long_contexts
        .iter()
        .all(|context| context.len() <= 4096 && context.ends_with(" entries")));

    let unknown_contexts: Vec<_> = fragments
        .iter()
        .filter(|fragment| fragment.sql.contains("/* unknown prefix */"))
        .collect();
    assert!(!unknown_contexts.is_empty());
    assert!(unknown_contexts
        .iter()
        .all(|fragment| fragment.context_sql.is_none()));

    let mut general_contexts: Vec<_> = fragments
        .iter()
        .filter(|fragment| fragment.sql.trim() == "RETURNING * /* after general fragment */")
        .filter_map(|fragment| fragment.context_sql.as_deref())
        .collect();
    general_contexts.sort_unstable();
    general_contexts.dedup();
    assert_eq!(
        general_contexts,
        [
            "DELETE FROM archived_entries WHERE true",
            "DELETE FROM entries WHERE true"
        ]
    );

    assert!(fragments.iter().any(|fragment| fragment.sql == "SELECT $1"));
    assert!(!fragments
        .iter()
        .any(|fragment| fragment.sql == "SELECT * FROM entries"));
}

#[test]
fn closed_relation_fragments_respect_the_prefix_budget() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/embedded/relation-prefix-budget.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let file = extract_embedded_sql_from_source(
        &path,
        &source,
        &EmbeddedSqlOptions::configured("@example/db", &["query".into()]),
    );
    for marker in ["single", "multiple", "fluent", "exact"] {
        let sql = format!("RETURNING * /* {marker} */");
        let observed: Vec<_> = file
            .call_fragments
            .values()
            .flatten()
            .filter(|fragment| fragment.sql.trim() == sql)
            .map(|fragment| fragment.context_sql.as_deref().map(str::len))
            .collect();
        assert!(!observed.is_empty(), "{marker}");
        let expected = (marker == "exact").then_some(4096);
        assert!(
            observed.into_iter().all(|context| context == expected),
            "{marker}"
        );
    }
}

#[test]
fn recovered_tail_requires_agreement_between_prefix_alternatives() {
    use crate::embedded::CallSqlPrefixEnd;

    let mut lines = include_str!(
        "../../../../../../test-cases/rules/postgres-no-offset/fixture/assembled-origin/prefix-alternatives.sql"
    )
    .lines();
    let token = lines.next().unwrap();
    let comment = lines.next().unwrap();
    let alternatives = [token.to_string(), comment.to_string()];
    assert_eq!(
        super::fragment::preceding_tokens(None, &alternatives),
        CallSqlPrefixEnd::Unclosed,
    );
    let alternatives = [comment.to_string(), format!("{token} {comment}")];
    let prefix = super::fragment::preceding_tokens(None, &alternatives);
    assert_eq!(prefix, CallSqlPrefixEnd::LineComment);
    assert_eq!(prefix.active_sql_start(token), None);
    assert_eq!(
        prefix.active_sql_start(&format!("{comment}\n{token}")),
        Some(comment.len())
    );

    let over_budget = token.repeat(super::super::MAX_PREFIX_BYTES / token.len() + 1);
    assert_eq!(
        super::fragment::preceding_tokens(None, &[over_budget]),
        CallSqlPrefixEnd::Unclosed,
    );
    assert_eq!(
        super::fragment::preceding_tokens(None, &[token.to_string()]),
        CallSqlPrefixEnd::TokenBoundary,
    );
}
