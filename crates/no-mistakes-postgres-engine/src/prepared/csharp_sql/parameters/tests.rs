use super::positional;
use crate::prepared::literal_sql::LiteralSql;

#[test]
fn a_tenth_parameter_moves_the_later_positions_on_its_line() {
    let mut sql = LiteralSql::new();
    sql.append("SELECT @a,@b,@c,@d,@e,@f,@g,@h,@i,", 3, false);
    sql.append("@j", 4, false);
    sql.append(", 1\n", 5, false);
    sql.append("FROM t", 6, false);

    let rewritten = positional(sql);

    assert_eq!(
        rewritten.text,
        "SELECT $1,$2,$3,$4,$5,$6,$7,$8,$9,$10, 1\nFROM t"
    );
    let positions = rewritten
        .positions
        .iter()
        .map(|position| (position.sql_line, position.sql_column, position.source_line))
        .collect::<Vec<_>>();
    // `, 1` started at column 37 and `$10` is one character longer than `@j`.
    assert_eq!(positions, [(1, 1, 3), (1, 35, 4), (1, 38, 5), (2, 1, 6)]);
}
