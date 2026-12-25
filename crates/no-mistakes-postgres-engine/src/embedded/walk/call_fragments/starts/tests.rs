use super::{QueryStart, MAX_STARTS};
use crate::embedded::{extract_embedded_sql_from_source, EmbeddedSqlOptions};
use std::path::Path;

/// The starts of every query of a saved case, by position in the file.
fn starts(name: &str) -> Vec<Vec<QueryStart>> {
    let cases = "../../test-cases/rules/postgres-json-relation-ids/fixture/unread-columns/src";
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(cases).join(name);
    let source = std::fs::read_to_string(&path).unwrap();
    let options = EmbeddedSqlOptions::configured("@example/db", &["query".into()]);
    let file = extract_embedded_sql_from_source(&path, &source, &options);
    let arms = file.object_queries.into_iter().map(|(span, query)| {
        let starts = query.arms.into_iter().flat_map(|arm| arm.starts);
        (span, starts.collect())
    });
    let mut found: Vec<_> = file.query_starts.into_iter().chain(arms).collect();
    found.retain(|(_, starts)| !starts.is_empty());
    found.sort_by_key(|(span, _)| *span);
    found.into_iter().map(|(_, starts)| starts).collect()
}

#[test]
fn equal_starts_of_chained_constants_are_kept_once() {
    let found = starts("chained-quiet.mts");
    let counts: Vec<_> = found.iter().map(Vec::len).collect();
    assert_eq!(counts, [1, 1, 32, 32]);
}

#[test]
fn over_the_limit_the_query_is_not_read() {
    let found = starts("chained-advised.mts");
    assert_eq!(found.len(), 4);
    for read in &found[..2] {
        assert_eq!(read.len(), 1);
        assert!(read[0].sql.starts_with("UPDATE events"));
    }
    // Eight choices give 256 ways to write the query, and none of them is kept.
    const { assert!(1 << 8 > MAX_STARTS) };
    for unread in &found[2..] {
        assert!(unread.len() <= 2, "{unread:?}");
        let known = |start: &QueryStart| !start.open || start.sql.contains("UPDATE");
        assert!(!unread.iter().any(known), "{unread:?}");
    }
}
