use super::{translate, Driver};
use crate::prepared::literal_sql::LiteralSql;

/// The text of adjacent literals, each on its own source line.
fn literals(parts: &[&str]) -> LiteralSql {
    let mut sql = LiteralSql::new();
    for (line, part) in (1..).zip(parts) {
        sql.append(part, line, false);
    }
    sql
}

fn translated(driver: Driver, parts: &[&str]) -> Option<String> {
    let mut sql = literals(parts);
    translate(&mut sql, driver)?;
    Some(sql.text)
}

fn columns(sql: &LiteralSql) -> Vec<u32> {
    sql.positions
        .iter()
        .map(|position| position.sql_column)
        .collect()
}

#[test]
fn markers_become_parameters_and_doubled_percent_signs_become_one() {
    for (text, expected) in [
        ("SELECT %s, %b, %t", "SELECT $1, $2, $3"),
        ("SELECT %(id)s, %(Id)b, %(id)s", "SELECT $1, $2, $1"),
        ("SELECT '%%s', '100%%'", "SELECT '%s', '100%'"),
        ("SELECT '%s' -- %s", "SELECT '$1' -- $2"),
        ("SELECT 1", "SELECT 1"),
        ("SELECT 1 %", "SELECT 1 %"),
        ("SELECT %\n", "SELECT %\n"),
    ] {
        assert_eq!(
            translated(Driver::Psycopg, &[text]).as_deref(),
            Some(expected),
            "{text}"
        );
    }
    assert_eq!(
        translated(Driver::Psycopg, &["SELECT %", "(id)", "s"]).as_deref(),
        Some("SELECT $1")
    );
}

#[test]
fn text_the_driver_rejects_stays_unread() {
    for text in [
        "SELECT '%a'",
        "SELECT 1 % 2",
        "SELECT %d",
        "SELECT %(id)",
        "SELECT %(id)%",
        "SELECT %(id)\n",
        "SELECT %(id",
        "SELECT %()s",
        "SELECT %(i\nd)s",
        "SELECT %s, %(id)s",
        "SELECT %(id)s, %(id)t",
    ] {
        assert_eq!(translated(Driver::Psycopg, &[text]), None, "{text}");
    }
    for text in ["SELECT %b", "SELECT %(id)t", "SELECT 1 %", "SELECT %\n"] {
        assert_eq!(translated(Driver::Psycopg2, &[text]), None, "{text}");
    }
}

#[test]
fn only_psycopg2_parenthesizes_a_parameter_after_in() {
    let written = "SELECT 1 WHERE a IN %s AND b IN (%s) AND \"in\" = %s";
    assert_eq!(
        translated(Driver::Psycopg2, &[written]).as_deref(),
        Some("SELECT 1 WHERE a IN ($1) AND b IN ($2) AND \"in\" = $3")
    );
    assert_eq!(
        translated(
            Driver::Psycopg2,
            &["SELECT 'é IN %%' WHERE a IN\n%(a)s AND b NOT in /* é */ %(b)s"]
        )
        .as_deref(),
        Some("SELECT 'é IN %' WHERE a IN\n($1) AND b NOT in /* é */ ($2)")
    );
    assert_eq!(
        translated(Driver::Psycopg, &["SELECT 1 WHERE a IN %s"]).as_deref(),
        Some("SELECT 1 WHERE a IN $1")
    );
}

#[test]
fn positions_stay_on_the_characters_they_named() {
    // `é` is one column and two bytes.
    let mut shorter = literals(&["é %(long_name)s ", "%% ", "OFFSET\n", "%s"]);
    assert_eq!(columns(&shorter), [1, 17, 20, 1]);
    shorter.replace(&[(3..16, "$1".into()), (17..19, "%".into())]);
    assert_eq!(shorter.text, "é $1 % OFFSET\n%s");
    assert_eq!(columns(&shorter), [1, 6, 8, 1]);

    // A position inside a marker moves to where the parameter starts.
    let mut split = literals(&["a %", "s b"]);
    translate(&mut split, Driver::Psycopg).unwrap();
    assert_eq!(split.text, "a $1 b");
    assert_eq!(columns(&split), [1, 3]);

    let mut longer = literals(&["x IN %s ", "y"]);
    translate(&mut longer, Driver::Psycopg2).unwrap();
    assert_eq!(longer.text, "x IN ($1) y");
    assert_eq!(columns(&longer), [1, 11]);
}

#[test]
fn psycopg3_sends_a_percent_sign_before_a_line_break() {
    let parts = ["a %\n", "2 = %(long_name)s ", "x"];
    let mut sql = literals(&parts);
    translate(&mut sql, Driver::Psycopg).unwrap();
    assert_eq!(sql.text, "a %\n2 = $1 x");
    assert_eq!(columns(&sql), [1, 1, 8]);
    assert_eq!(translated(Driver::Psycopg2, &parts), None);
}
