use super::{fill, sql_partial_relations, Fill, UNREAD_PART};
use crate::parse::parse_postgres_sql;
use crate::template_relations::sql_statement_relations;

/// `<>` is an unread part. A row is a line, a column, a name and `!` for a
/// write.
fn relations(sql: &str) -> Option<Vec<String>> {
    let found = sql_partial_relations(&sql.replace("<>", UNREAD_PART))?;
    let rows = found.relations.iter().map(|row| {
        let name = (row.schema.iter().chain([&row.name])).cloned();
        let write = if row.access == crate::access::SqlAccess::Write {
            "!"
        } else {
            ""
        };
        let name = name.collect::<Vec<_>>().join(".");
        format!("{}:{} {name}{write}", row.line, row.column)
    });
    Some(rows.collect())
}

#[test]
fn a_gap_takes_what_fits_where_it_is() {
    for sql in [
        "SELECT * FROM t WHERE a = <>",
        "SELECT * FROM t WHERE <> a = 1",
        "SELECT * FROM t WHERE <> NOT IN (1)",
        "SELECT * FROM t WHERE (<> OR b = 2)",
        "SELECT * FROM t WHERE <><> = 3",
        "SELECT * FROM t WHERE a IN <>",
        "SELECT * FROM t WHERE a IN (<>)",
        "SELECT * FROM t WHERE a IS <>",
        "SELECT * FROM t WHERE a IS NOT <>",
        "SELECT * FROM t WHERE EXISTS <>",
        "SELECT * FROM t WHERE EXISTS (<>)",
        "SELECT * FROM t <> ORDER BY a <>",
        "SELECT * FROM t i $1 WHERE i.a = <>",
        "SELECT * FROM t i sql_placeholder_2 WHERE i.a = <>",
        "SELECT * FROM (<>) x JOIN t ON <>",
        "SELECT * FROM t, <>",
        "SELECT <> FROM t",
        "SELECT a, <> FROM t",
        "SELECT a, f(b, c), <> FROM t",
        "SELECT * FROM t UNION <>",
        "SELECT * FROM t UNION ALL <>",
        "INSERT INTO t (a) VALUES <>",
        "INSERT INTO t (a) VALUES (1), <>",
        "UPDATE t SET <>",
        "UPDATE t SET a = 1, <> WHERE b = 2",
        "UPDATE t SET a = CASE id <> END",
        "UPDATE t SET a = CASE id WHEN 1 THEN (2) <> ELSE 3 END",
        "WITH x AS (<>) SELECT * FROM t",
        "WITH x AS (SELECT 1), <> SELECT * FROM t",
    ] {
        let filled = fill(&sql.replace("<>", UNREAD_PART), Fill::Fit);
        assert!(parse_postgres_sql(&filled).is_ok(), "{sql}\n{filled}");
        let rows = relations(sql).unwrap();
        assert_eq!(rows.len(), 1, "{sql}: {rows:?}");
        assert!(rows[0].trim_end_matches('!').ends_with(" t"), "{rows:?}");
    }
}

/// No list of words says where a name fits, but a text that parses with one
/// there keeps its relations.
#[test]
fn a_gap_no_word_explains_takes_a_name() {
    for sql in [
        "INSERT INTO t (a) VALUES (1) ON CONFLICT ON CONSTRAINT <> DO NOTHING",
        "SELECT * FROM t i FOR UPDATE OF <>",
        "ALTER TABLE t ADD COLUMN <> text",
        "ALTER TABLE t DROP COLUMN <>",
        "SELECT * FROM t ORDER BY a COLLATE <>",
        "SELECT * FROM t<> ORDER BY a COLLATE <>",
    ] {
        let text = sql.replace("<>", UNREAD_PART);
        for found in [sql_statement_relations(&text), sql_partial_relations(&text)] {
            let names: Vec<_> = found.unwrap().relations;
            assert_eq!(names.len(), 1, "{sql}: {names:?}");
            assert_eq!(names[0].name, "t", "{sql}");
        }
    }
    // The mark was part of an alias here.
    let text = "SELECT * FROM t ORDER<>".replace("<>", UNREAD_PART);
    let found = sql_statement_relations(&text).unwrap();
    assert_eq!(found.relations[0].name, "t");
}

#[test]
fn a_text_without_its_end_is_completed_there() {
    for (sql, expected) in [
        (
            "WITH x AS (SELECT * FROM t WHERE a = ",
            Some(vec!["1:26 t"]),
        ),
        ("SELECT * FROM t WHERE a = ANY(ARRAY[", Some(vec!["1:15 t"])),
        ("SELECT CASE WHEN a THEN b ", Some(vec![])),
        ("INSERT INTO t (a, b", Some(vec!["1:13 t!"])),
        ("INSERT INTO t ", Some(vec!["1:13 t!"])),
        ("UPDATE t ", Some(vec!["1:8 t!"])),
        (
            "AND a IN (SELECT id FROM s.t WHERE ",
            Some(vec!["1:26 s.t"]),
        ),
        // Its start is missing, so nothing says what its names are.
        (") SELECT * FROM t WHERE ", None),
        ("a] FROM t WHERE ", None),
        ("SELECT * FROM t WHERE a = 'open", None),
        ("please read FROM the manual AND ", None),
    ] {
        let expected = expected.map(|rows| rows.into_iter().map(str::to_string).collect());
        assert_eq!(relations(sql), expected, "{sql}");
    }
}

#[test]
fn an_unread_name_is_no_relation() {
    for sql in [
        "SELECT * FROM <>",
        "SELECT * FROM s.<>",
        "SELECT * FROM <>.t",
        "SELECT * FROM t_<>",
        "SELECT * FROM \"t <>\"",
        "SELECT * FROM <> WHERE <>.a = 1",
    ] {
        let found = sql_partial_relations(&sql.replace("<>", UNREAD_PART)).unwrap();
        assert!(found.relations.is_empty(), "{sql}: {found:?}");
        assert!(found.qualifiers.is_empty(), "{sql}: {found:?}");
    }
}

/// The caller maps a position back to the source, so a stand-in must not move
/// what follows it.
#[test]
fn a_position_is_the_one_in_the_text_as_given() {
    let sql = "SELECT * FROM a WHERE x IN (<>)\n AND y = <> AND EXISTS (SELECT 1 FROM b)";
    let text = sql.replace("<>", UNREAD_PART);
    let line = text.lines().nth(1).unwrap();
    let column = line[..line.find(" b)").unwrap()].chars().count() + 2;
    assert_eq!(
        relations(sql),
        Some(vec!["1:15 a".to_string(), format!("2:{column} b")])
    );
}

#[test]
fn subscript_recovery_does_not_claim_a_complete_parse() {
    let sql = include_str!("../../../../../fixtures/postgres-facts/source/subscript-relations.sql");
    let mut statements = sql.lines();
    let update = statements.next().unwrap();
    let insert = statements.next().unwrap();
    assert!(sql_statement_relations(update).is_none());
    assert!(sql_statement_relations(insert).is_none());
    assert_eq!(relations(update).unwrap(), ["1:8 bins!", "1:45 feed"]);
    assert_eq!(relations(insert).unwrap(), ["1:13 bins!"]);
    assert!(relations(statements.next().unwrap()).is_none());
}
