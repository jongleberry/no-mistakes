use super::super::{pin_unmapped, pinned, replace, EmbeddedSqlSourcePosition};

fn places(positions: &[EmbeddedSqlSourcePosition]) -> Vec<(u32, u32, u32)> {
    positions
        .iter()
        .map(|p| (p.sql_line, p.sql_column, p.source_line))
        .collect()
}

#[test]
fn every_line_of_inserted_text_reads_from_one_source_line() {
    assert_eq!(
        places(&pinned("a\nb\nc", 7, None)),
        [(1, 1, 7), (2, 1, 7), (3, 1, 7)]
    );

    let mut one_line = Vec::new();
    pin_unmapped(&mut one_line, "a", 7);
    assert!(one_line.is_empty());
}

#[test]
fn replacing_a_marker_moves_the_positions_after_it() {
    // `x = \0 0\0 y` on SQL line 1, then a second line from source line 9.
    let mut positions = pinned("a\nb", 4, None);
    positions[1].source_line = 9;
    positions.insert(
        1,
        EmbeddedSqlSourcePosition {
            sql_line: 1,
            sql_column: 9,
            source_line: 5,
            source_path: None,
            inserted: false,
        },
    );

    replace(&mut positions, 4, (1, 5), 3, "p\nqq");

    assert_eq!(
        places(&positions),
        [(1, 1, 4), (2, 1, 4), (2, 4, 5), (3, 1, 9)]
    );
}

#[test]
fn object_queries_and_dynamic_append_prefixes_pin_to_call_line() {
    use crate::embedded::{extract_embedded_sql_from_source, EmbeddedSqlOptions};

    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/embedded/pinned-unmapped-paths.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let facts = extract_embedded_sql_from_source(
        &path,
        &source,
        &EmbeddedSqlOptions::configured("@example/db", &["query".into()]),
    );
    let source_line_for = |sql: &str, positions: &[EmbeddedSqlSourcePosition], needle: &str| {
        let at = sql.find(needle).unwrap();
        let sql_line = sql[..at].bytes().filter(|b| *b == b'\n').count() as u32 + 1;
        let sql_col = sql[..at].rsplit('\n').next().unwrap().chars().count() as u32 + 1;
        positions
            .iter()
            .rfind(|p| (p.sql_line, p.sql_column) <= (sql_line, sql_col))
            .map(|p| p.source_line + sql_line - p.sql_line)
            .unwrap()
    };

    let object_calls: Vec<_> = facts
        .object_queries
        .values()
        .flat_map(|query| query.arms.iter().map(|arm| &arm.call))
        .collect();
    assert_eq!(object_calls.len(), 4, "{object_calls:?}");
    for (call, needle, expected) in [
        (object_calls[0], "OFFSET 5", 24),
        (object_calls[1], "ORDER BY id", 28),
        (object_calls[2], "OFFSET 5", 32),
        (object_calls[3], "ORDER BY id", 36),
    ] {
        let sql = call.sql_text.as_deref().unwrap();
        assert_eq!(
            source_line_for(sql, &call.sql_source_positions, needle),
            expected,
            "{sql}"
        );
    }

    let dynamic_calls: Vec<_> = facts
        .calls
        .iter()
        .filter(|call| call.line == 40 || call.line == 44)
        .collect();
    assert_eq!(dynamic_calls.len(), 2, "{dynamic_calls:?}");
    for (call, needle, expected) in [
        (dynamic_calls[0], "OFFSET 5", 40),
        (dynamic_calls[1], "ORDER BY id", 44),
    ] {
        let sql = call.sql_text.as_deref().unwrap();
        assert_eq!(
            source_line_for(sql, &call.sql_source_positions, needle),
            expected,
            "{sql}"
        );
    }
}
