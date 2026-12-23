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
            inserted_line: None,
        },
    );

    replace(&mut positions, 4, (1, 5), 3, "p\nqq");

    assert_eq!(
        places(&positions),
        [(1, 1, 4), (2, 1, 4), (2, 4, 5), (3, 1, 9)]
    );
}
