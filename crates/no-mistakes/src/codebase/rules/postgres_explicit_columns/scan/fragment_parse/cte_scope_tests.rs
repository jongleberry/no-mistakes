use super::super::fragment_ast::FragmentStar;
use super::cte_scope::visible_ctes_for_stars;
use super::{extract_fragment_stars, parse_context};

fn star_at(line: usize, column: usize) -> FragmentStar {
    FragmentStar {
        returning: false,
        physical_target: false,
        qualifier: None,
        relation: Some("users".to_string()),
        within_function: None,
        line,
        column,
    }
}

#[test]
fn visible_ctes_tracks_split_non_recursive_and_recursive_boundaries() {
    let empty: Vec<String> = Vec::new();

    // Non-recursive body hides nothing; closing paren exposes the CTE.
    assert_eq!(
        visible_ctes_for_stars(
            "WITH users AS (",
            "SELECT * FROM users",
            &[star_at(1, 8)],
            false
        ),
        vec![empty.clone()]
    );
    assert_eq!(
        visible_ctes_for_stars(
            "WITH users AS (SELECT * FROM users",
            ") SELECT * FROM users",
            &[star_at(1, 10)],
            false
        ),
        vec![vec!["users".to_string()]]
    );
    assert_eq!(
        visible_ctes_for_stars(
            "WITH users AS (",
            "SELECT * FROM users) SELECT * FROM users",
            &[star_at(1, 29), star_at(1, 8)],
            false
        ),
        vec![vec!["users".to_string()], empty.clone()]
    );

    // Split across WITH, RECURSIVE, comma, AS, NOT MATERIALIZED.
    assert_eq!(
        visible_ctes_for_stars(
            "WITH ",
            "users AS (SELECT * FROM users) SELECT * FROM users",
            &[star_at(1, 18), star_at(1, 39)],
            false
        ),
        vec![empty.clone(), vec!["users".to_string()]]
    );
    assert_eq!(
        visible_ctes_for_stars(
            "WITH ",
            "RECURSIVE users AS (SELECT * FROM users)",
            &[star_at(1, 28)],
            false
        ),
        vec![vec!["users".to_string()]]
    );
    assert_eq!(
        visible_ctes_for_stars(
            "WITH RECURSIVE ",
            "users AS (SELECT * FROM users)",
            &[star_at(1, 18)],
            false
        ),
        vec![vec!["users".to_string()]]
    );
    assert_eq!(
        visible_ctes_for_stars(
            "WITH a AS (SELECT 1),",
            " users AS (SELECT * FROM users) SELECT * FROM users",
            &[star_at(1, 19), star_at(1, 40)],
            false
        ),
        vec![
            vec!["a".to_string()],
            vec!["a".to_string(), "users".to_string()]
        ]
    );
    assert_eq!(
        visible_ctes_for_stars(
            "WITH RECURSIVE a AS (SELECT 1), ",
            "b AS (SELECT * FROM b)",
            &[star_at(1, 14)],
            false
        ),
        vec![vec!["a".to_string(), "b".to_string()]]
    );
    assert_eq!(
        visible_ctes_for_stars(
            "WITH users AS NOT MATERIALIZED ",
            "(SELECT * FROM users) SELECT * FROM users",
            &[star_at(1, 9), star_at(1, 30)],
            false
        ),
        vec![empty.clone(), vec!["users".to_string()]]
    );
    assert_eq!(
        visible_ctes_for_stars(
            "WITH users AS ",
            "MATERIALIZED (SELECT * FROM users) SELECT * FROM users",
            &[star_at(1, 22), star_at(1, 43)],
            false
        ),
        vec![empty.clone(), vec!["users".to_string()]]
    );
}

#[test]
fn visible_ctes_handles_resets_non_cte_with_and_nested_recursive_scopes() {
    let empty: Vec<String> = Vec::new();

    // Non-CTE WITH modifiers do not register CTEs.
    assert!(parse_context("SELECT * FROM fn() WITH ORDINALITY AS g(n, ord)")
        .ctes
        .is_empty());
    assert_eq!(
        visible_ctes_for_stars(
            "WITH users AS",
            " g SELECT * FROM users",
            &[star_at(1, 11)],
            false
        ),
        vec![empty.clone()]
    );
    assert_eq!(
        visible_ctes_for_stars(
            "WITH ",
            "ORDINALITY AS g SELECT * FROM g",
            &[star_at(1, 24)],
            false
        ),
        vec![empty.clone()]
    );

    // Semicolon resets top-level CTE scope.
    assert_eq!(
        visible_ctes_for_stars(
            "WITH users AS (SELECT 1) SELECT 1",
            "; SELECT * FROM users",
            &[star_at(1, 10)],
            false
        ),
        vec![empty.clone()]
    );
    assert!(parse_context("WITH RECURSIVE a AS (SELECT 1);").ctes.is_empty());

    // Prefix with no WITH takes the fast path.
    assert_eq!(
        visible_ctes_for_stars(
            "SELECT 1 FROM other",
            "SELECT * FROM users",
            &[star_at(1, 8)],
            false
        ),
        vec![empty.clone()]
    );

    // Opaque appends and raw holes drop nested CTEs but keep top-level CTEs.
    assert_eq!(
        visible_ctes_for_stars(
            "SELECT id FROM (WITH users AS (SELECT id FROM users) SELECT id FROM users",
            "SELECT * FROM users",
            &[star_at(1, 8)],
            true
        ),
        vec![empty.clone()]
    );
    assert_eq!(
        visible_ctes_for_stars(
            "SELECT id FROM (WITH users AS (SELECT id FROM users) SELECT id FROM users WHERE TRUE sql_placeholder_1",
            "SELECT * FROM users",
            &[star_at(1, 8)],
            false
        ),
        vec![empty.clone()]
    );
    assert_eq!(
        visible_ctes_for_stars(
            "WITH users AS (SELECT id FROM users)",
            "SELECT * FROM users",
            &[star_at(1, 8)],
            true
        ),
        vec![vec!["users".to_string()]]
    );

    // Nested WITH RECURSIVE stops at enclosing RParen; malformed comma stops cleanly.
    assert!(parse_context("SELECT (WITH RECURSIVE a AS (SELECT 1) SELECT 1)")
        .ctes
        .is_empty());
    assert!(parse_context("WITH RECURSIVE a AS (SELECT 1), 1").ctes == vec!["a"]);
    assert_eq!(
        parse_context("WITH a AS (SELECT 1), 1 SELECT 1").ctes,
        vec!["a"]
    );

    // Forward sibling visibility in incomplete WITH RECURSIVE token fallback.
    assert!(extract_fragment_stars(
        "WITH RECURSIVE a AS (SELECT * FROM b), b AS (SELECT 1) SELECT id FROM a WHERE ",
        None
    )
    .is_empty());

    // Star past end of fragment tokens still resolves cleanly.
    assert_eq!(
        visible_ctes_for_stars(
            "WITH users AS (SELECT 1)",
            "SELECT 1",
            &[star_at(9, 1)],
            false
        ),
        vec![vec!["users".to_string()]]
    );

    // Multi-line wrapped fragment preserves column on line > 1.
    let wrapped_multiline = extract_fragment_stars(",\n * FROM users", Some("SELECT id"));
    assert_eq!(wrapped_multiline.len(), 1);
    assert_eq!(wrapped_multiline[0].line, 2);
    assert_eq!(wrapped_multiline[0].column, 2);

    // Fallback position is preserved when sqlparser emits an empty location.
    assert_eq!(
        super::super::fragment_ast::span_pos(sqlparser::tokenizer::Location::empty(), (2, 5)),
        (2, 5)
    );
    assert_eq!(
        super::super::fragment_ast::span_pos(sqlparser::tokenizer::Location::new(3, 4), (2, 5)),
        (3, 4)
    );
}
