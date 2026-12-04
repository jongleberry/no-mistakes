use super::*;

#[test]
fn placeholders_are_dropped_only_as_whole_words() {
    assert_eq!(
        strip_placeholders(
            "WHERE a = b sql_placeholder_12) x sql_placeholder_ my_sql_placeholder_3"
        ),
        "WHERE a = b ) x sql_placeholder_ my_sql_placeholder_3"
    );
}

#[test]
fn narrowing_follows_the_joined_statement() {
    let lines = |sql: &str| {
        narrowed_stars(sql).map(|keys| keys.into_keys().map(|key| key.0).collect::<Vec<_>>())
    };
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

#[test]
fn narrowing_tells_stars_on_one_line_apart() {
    let keys = narrowed_stars(
        "SELECT p.*, c.id FROM posts p JOIN LATERAL ( SELECT * FROM users ) c ON TRUE",
    )
    .unwrap();
    assert_eq!(keys.len(), 1);
    assert!(keys
        .keys()
        .all(|key| key.1.as_deref() == Some("users") && key.2.is_none()));
}

#[test]
fn narrowing_counts_survivors_among_identical_stars() {
    let keys =
        narrowed_stars("SELECT u.id, v.* FROM (SELECT * FROM users) u, (SELECT * FROM users) v")
            .unwrap();
    assert_eq!(keys.values().copied().collect::<Vec<_>>(), vec![1]);
}
