use super::super as fragments;
use super::*;

fn trusted(options: EmbeddedSqlOptions) -> EmbeddedSqlOptions {
    options.with_trusted_sql_tags(&[crate::codebase::postgres::TrustedSqlTag {
        module: "@example/db".into(),
        name: "sql".into(),
    }])
}

#[test]
fn builder_fragments_retain_marker_positions_across_cache_keys_and_wrappers() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-sql-shape-policy/fixture/builder-fragment-provenance/src/fragments.mts",
    );
    let source = std::fs::read_to_string(&path).unwrap();
    let embedded = crate::codebase::postgres::extract_embedded_sql_from_source(
        &path,
        &source,
        &trusted(EmbeddedSqlOptions::default()),
    );
    assert_eq!(embedded.fragments.len(), 3);
    assert_eq!(
        embedded.fragments[0].sql_text,
        embedded.fragments[1].sql_text
    );
    assert_ne!(
        embedded.fragments[0].recovered_placeholder_positions,
        embedded.fragments[1].recovered_placeholder_positions
    );

    let prepared = fragments::collect(&embedded);
    assert_eq!(prepared.len(), 3);
    assert!(!Arc::ptr_eq(
        &prepared[0].statements,
        &prepared[1].statements
    ));
    let has_id_cursor = |fragment: &fragments::PreparedSqlFragment| {
        fragment.statements.sweeps.iter().any(|sweep| {
            sweep
                .conjuncts
                .iter()
                .any(|conjunct| conjunct.cursor_columns == ["id"])
        })
    };
    assert!(has_id_cursor(&prepared[0]));
    assert!(!has_id_cursor(&prepared[1]));
    assert!(has_id_cursor(&prepared[2]));
}

#[test]
fn executed_sql_suppression_matches_marker_provenance() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-sql-shape-policy/fixture/builder-fragment-provenance/src/executed-fragment.mts",
    );
    let source = std::fs::read_to_string(&path).unwrap();
    let embedded = crate::codebase::postgres::extract_embedded_sql_from_source(
        &path,
        &source,
        &trusted(EmbeddedSqlOptions::configured("", &["query".to_string()])),
    );
    let executed = embedded
        .calls
        .iter()
        .find(|call| {
            call.sql_text
                .as_deref()
                .is_some_and(|sql| sql.contains("sql_placeholder_1"))
        })
        .expect("fixture query should be recovered");
    let fragment = embedded
        .fragments
        .iter()
        .find(|fragment| {
            fragment.sql_text == executed.sql_text
                && fragment.recovered_placeholder_positions
                    != executed.recovered_placeholder_positions
        })
        .expect("same-text builder fragment should be recovered");
    let fragment_line = fragment.line;
    let prepared = fragments::collect(&embedded);
    assert!(prepared
        .iter()
        .any(|prepared_fragment| prepared_fragment.line == fragment_line));

    // A call with identical recovered text and positions suppresses the corresponding fragment.
    let mut duplicate_call = executed.clone();
    duplicate_call.sql_text = fragment.sql_text.clone();
    duplicate_call.recovered_placeholder_positions =
        fragment.recovered_placeholder_positions.clone();
    let mut duplicate_facts = embedded.clone();
    duplicate_facts.calls.push(duplicate_call);
    assert!(!fragments::collect(&duplicate_facts)
        .iter()
        .any(|prepared_fragment| prepared_fragment.line == fragment_line));
}

#[test]
fn fragment_origin_maps_unique_tokens_and_rejects_ambiguous_text() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-offset/fixture/assembled-origin/query.ts",
    ));
    let sql = " FROM café\n ORDER BY id OFFSET 10";
    let unique = fragments::locations::FragmentOrigin {
        span: (0, source.find("const ambiguous").unwrap() as u32),
        sql: sql.into(),
        prefix_size: "SELECT".len(),
    };
    assert_eq!(unique.position(source, 1, 8), source.find("FROM"));
    assert_eq!(unique.position(source, 2, 14), source.find("OFFSET 10"));
    assert_eq!(unique.position(source, 1, 1), None);
    assert_eq!(unique.position(source, 0, 8), None);
    let mid_character = source.find('é').unwrap() as u32 + 1;
    let misaligned = fragments::locations::FragmentOrigin {
        span: (mid_character, unique.span.1),
        sql: sql.into(),
        prefix_size: unique.prefix_size,
    };
    assert_eq!(misaligned.position(source, 1, 8), None);
    assert_eq!(unique.position(source, 3, 1), None);
    assert_eq!(unique.position(source, 2, 80), None);
    let ambiguous = fragments::locations::FragmentOrigin {
        span: (unique.span.1, source.len() as u32),
        sql: " OFFSET 20".into(),
        prefix_size: 0,
    };
    assert_eq!(ambiguous.position(source, 1, 2), None);
    let wrong_span = fragments::locations::FragmentOrigin {
        span: unique.span,
        ..ambiguous
    };
    assert_eq!(wrong_span.position(source, 1, 2), None);
}

#[test]
fn fragment_byte_origins_require_a_statement_location_projection() {
    use crate::codebase::postgres::{SqlByteOrigins, SqlStatementFileFacts};

    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-offset/fixture/assembled-origin/query.ts",
    ));
    let offset = source.find("OFFSET 10").unwrap();
    let sql = &source[offset..offset + "OFFSET 10".len()];
    let origins =
        SqlByteOrigins::from((offset as u32..(offset + sql.len()) as u32).collect::<Vec<_>>());
    assert!(fragments::locations::collect(
        &SqlStatementFileFacts::default(),
        sql,
        sql,
        &origins,
        0,
    )
    .is_empty());
}
