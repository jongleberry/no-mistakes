use super::*;

#[test]
fn placeholders_are_dropped_only_as_whole_words() {
    assert_eq!(
        strip_placeholders("WHERE a = b sql_placeholder_12) x sql_placeholder_ my_sql_placeholder_3"),
        "WHERE a = b ) x sql_placeholder_ my_sql_placeholder_3"
    );
}

#[test]
fn narrowing_follows_the_joined_statement() {
    let lines = |sql: &str| narrowed_star_lines(sql).map(|lines| lines.into_iter().collect::<Vec<_>>());
    assert_eq!(
        lines("SELECT c.id FROM o JOIN LATERAL (SELECT * FROM users c sql_placeholder_1) c ON"),
        Some(vec![1])
    );
    assert_eq!(
        lines("SELECT c.* FROM o JOIN LATERAL (SELECT * FROM users c) c ON TRUE"),
        Some(vec![])
    );
    assert_eq!(lines("SELECT * FROM users u JOIN ("), None);
}
