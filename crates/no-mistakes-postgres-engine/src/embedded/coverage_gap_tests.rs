use super::tests::{fixture, read_fixture};
use super::{
    extract_embedded_sql_from_program_with_projections, extract_embedded_sql_from_source,
    EmbeddedSqlCall, EmbeddedSqlFileFacts, EmbeddedSqlOptions, TrustedSqlTag,
};
use std::collections::BTreeSet;

mod origins_and_transactions;

fn options() -> EmbeddedSqlOptions {
    EmbeddedSqlOptions::configured("@example/db", &[]).with_trusted_sql_tags(&[TrustedSqlTag {
        module: "@example/db".into(),
        name: "sql".into(),
    }])
}

fn source(name: &str) -> (std::path::PathBuf, String) {
    (fixture(name), read_fixture(name))
}

fn extract(name: &str) -> (String, EmbeddedSqlFileFacts) {
    let (path, source) = source(name);
    let facts = extract_embedded_sql_from_source(&path, &source, &options());
    (source, facts)
}

fn project(name: &str, exact: bool) -> (String, EmbeddedSqlFileFacts) {
    let (path, text) = source(name);
    let options = EmbeddedSqlOptions::configured("@example/db", &["query".into()]);
    let facts = no_mistakes_ts_facts::ast::with_program(&path, &text, |program, source| {
        extract_embedded_sql_from_program_with_projections(
            &path,
            program,
            source,
            &options,
            (false, exact),
        )
    })
    .expect("parse");
    (text, facts)
}

fn calls_in<'a>(
    source: &str,
    facts: &'a EmbeddedSqlFileFacts,
    name: &str,
) -> Vec<&'a EmbeddedSqlCall> {
    let marker = format!("function {name}");
    let start = source
        .find(&marker)
        .unwrap_or_else(|| panic!("missing {name}"));
    let line_of = |index: usize| {
        source[..index]
            .bytes()
            .filter(|byte| *byte == b'\n')
            .count() as u32
            + 1
    };
    let start_line = line_of(start);
    let after = start + marker.len();
    let end = source[after..]
        .find("\nexport ")
        .map(|offset| after + offset)
        .unwrap_or(source.len());
    let end_line = line_of(end);
    facts
        .calls
        .iter()
        .filter(|call| (start_line..end_line).contains(&call.line))
        .collect()
}

fn seen_call(call: &EmbeddedSqlCall) -> String {
    format!(
        "{}{}",
        if call.is_unanalyzable() {
            "unanalyzable "
        } else {
            ""
        },
        sqls(call).into_iter().collect::<Vec<_>>().join("|")
    )
}

fn sqls(call: &EmbeddedSqlCall) -> BTreeSet<String> {
    if call.variants.is_empty() {
        call.sql_text.iter().cloned().collect()
    } else {
        call.variants
            .iter()
            .map(|variant| variant.sql_text.clone())
            .collect()
    }
}

fn only<'a>(source: &str, facts: &'a EmbeddedSqlFileFacts, name: &str) -> &'a EmbeddedSqlCall {
    let calls = calls_in(source, facts, name);
    assert_eq!(calls.len(), 1, "{name}: {calls:#?}");
    calls[0]
}

#[test]
fn coverage_gap_clauses_guards_and_literals() {
    let (source, facts) = extract("coverage-gap.ts");
    let mut problems = Vec::new();
    for (name, expected) in [
        ("numericHole", "n=1 SELECT 1"),
        ("nestedFlag", "n=1 SELECT a|SELECT b|SELECT c|SELECT d"),
        ("constrainedPiece", "n=1 SELECT a|SELECT b|SELECT c"),
        ("plainHole", "n=1 SELECT orders"),
        ("literalRead", "n=1 SELECT 1"),
        ("stringKey", "n=1 SELECT orders"),
        ("guardedTables", "n=1 SELECT accounts|SELECT orders"),
        ("nullByte", "n=1 SELECT \0 a"),
        ("escapedNewline", "n=1 SELECT \n"),
        ("markedHole", "n=1 SELECT \u{10FFFE}"),
        ("mutatingTest", "n=1 unanalyzable SELECT sql_placeholder_1"),
        ("spreadBuilderValues", "n=1 unanalyzable sql_placeholder_1"),
        ("numericKey", "n=1 unanalyzable SELECT sql_placeholder_1"),
        ("deepTemplate", "n=1 unanalyzable SELECT sql_placeholder_1"),
        ("spreadConstructor", "n=1 unanalyzable SELECT "),
        ("emptyElement", "n=1 unanalyzable SELECT "),
        ("missingHasArgument", "n=1 unanalyzable SELECT "),
        ("spreadHasArgument", "n=1 unanalyzable SELECT "),
        ("bareAppend", "n=1 unanalyzable SELECT 1"),
        ("spreadAppend", "n=1 unanalyzable SELECT 1"),
    ] {
        let calls = calls_in(&source, &facts, name);
        let body = calls
            .iter()
            .map(|call| seen_call(call))
            .collect::<Vec<_>>()
            .join("; ");
        let actual = format!("n={} {body}", calls.len());
        if actual != expected {
            problems.push(format!("{name}: {actual}"));
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}
