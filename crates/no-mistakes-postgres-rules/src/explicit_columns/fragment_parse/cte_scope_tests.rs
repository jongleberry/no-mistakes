use super::super::fragment_ast::types::span_pos;
use super::super::fragment_ast::FragmentStar;
use super::cte_scope::visible_ctes_for_stars;
use super::{extract_fragment_stars, parse_context};
use sqlparser::tokenizer::Location;

type CteCase<'a> = (
    &'a str,
    &'a str,
    &'a [(usize, usize)],
    bool,
    &'a [&'a [&'a str]],
);

fn check_ctes(ctx: &str, frag: &str, positions: &[(usize, usize)], opaque: bool, want: &[&[&str]]) {
    let stars: Vec<_> = positions
        .iter()
        .map(|&(line, column)| FragmentStar {
            returning: false,
            physical_target: false,
            qualifier: None,
            relation: Some("users".to_string()),
            within_function: None,
            line,
            column,
            kind: Default::default(),
        })
        .collect();
    let got = visible_ctes_for_stars(ctx, frag, &stars, opaque);
    let expected: Vec<Vec<String>> = want
        .iter()
        .map(|row| row.iter().map(|s| (*s).to_string()).collect())
        .collect();
    assert_eq!(got, expected, "ctx={ctx:?} frag={frag:?} opaque={opaque}");
}

#[test]
fn visible_ctes_tracks_split_non_recursive_and_recursive_boundaries() {
    let cases: &[CteCase<'_>] = &[
        (
            "WITH users AS (",
            "SELECT * FROM users",
            &[(1, 8)],
            false,
            &[&[]],
        ),
        (
            "WITH users AS (SELECT * FROM users",
            ") SELECT * FROM users",
            &[(1, 10)],
            false,
            &[&["users"]],
        ),
        (
            "WITH users AS (",
            "SELECT * FROM users) SELECT * FROM users",
            &[(1, 29), (1, 8)],
            false,
            &[&["users"], &[]],
        ),
        (
            "WITH ",
            "users AS (SELECT * FROM users) SELECT * FROM users",
            &[(1, 18), (1, 39)],
            false,
            &[&[], &["users"]],
        ),
        (
            "WITH ",
            "RECURSIVE users AS (SELECT * FROM users)",
            &[(1, 28)],
            false,
            &[&["users"]],
        ),
        (
            "WITH RECURSIVE ",
            "users AS (SELECT * FROM users)",
            &[(1, 18)],
            false,
            &[&["users"]],
        ),
        (
            "WITH a AS (SELECT 1),",
            " users AS (SELECT * FROM users) SELECT * FROM users",
            &[(1, 19), (1, 40)],
            false,
            &[&["a"], &["a", "users"]],
        ),
        (
            "WITH RECURSIVE a AS (SELECT 1), ",
            "b AS (SELECT * FROM b)",
            &[(1, 14)],
            false,
            &[&["a", "b"]],
        ),
        (
            "WITH users AS NOT MATERIALIZED ",
            "(SELECT * FROM users) SELECT * FROM users",
            &[(1, 9), (1, 30)],
            false,
            &[&[], &["users"]],
        ),
        (
            "WITH users AS ",
            "MATERIALIZED (SELECT * FROM users) SELECT * FROM users",
            &[(1, 22), (1, 43)],
            false,
            &[&[], &["users"]],
        ),
    ];
    for &(ctx, frag, pos, opaque, want) in cases {
        check_ctes(ctx, frag, pos, opaque, want);
    }
}

#[test]
fn visible_ctes_handles_resets_non_cte_with_and_nested_recursive_scopes() {
    let cases: &[CteCase<'_>] = &[
        ("WITH users AS", " g SELECT * FROM users", &[(1, 11)], false, &[&[]]),
        ("WITH ", "ORDINALITY AS g SELECT * FROM g", &[(1, 24)], false, &[&[]]),
        (
            "WITH users AS (SELECT 1) SELECT 1",
            "; SELECT * FROM users",
            &[(1, 10)],
            false,
            &[&[]],
        ),
        ("SELECT 1 FROM other", "SELECT * FROM users", &[(1, 8)], false, &[&[]]),
        (
            "SELECT id FROM (WITH users AS (SELECT id FROM users) SELECT id FROM users",
            "SELECT * FROM users",
            &[(1, 8)],
            true,
            &[&[]],
        ),
        (
            "SELECT id FROM (WITH users AS (SELECT id FROM users) SELECT id FROM users WHERE TRUE sql_placeholder_1",
            "SELECT * FROM users",
            &[(1, 8)],
            false,
            &[&[]],
        ),
        (
            "WITH users AS (SELECT id FROM users)",
            "SELECT * FROM users",
            &[(1, 8)],
            true,
            &[&["users"]],
        ),
        ("WITH users AS (SELECT 1)", "SELECT 1", &[(9, 1)], false, &[&["users"]]),
    ];
    for &(ctx, frag, pos, opaque, want) in cases {
        check_ctes(ctx, frag, pos, opaque, want);
    }

    assert!(
        parse_context("SELECT * FROM fn() WITH ORDINALITY AS g(n, ord)")
            .ctes
            .is_empty()
    );
    assert!(parse_context("WITH RECURSIVE a AS (SELECT 1);")
        .ctes
        .is_empty());
    assert!(
        parse_context("SELECT (WITH RECURSIVE a AS (SELECT 1) SELECT 1)")
            .ctes
            .is_empty()
    );
    assert_eq!(
        parse_context("WITH RECURSIVE a AS (SELECT 1), 1").ctes,
        vec!["a"]
    );
    assert_eq!(
        parse_context("WITH a AS (SELECT 1), 1 SELECT 1").ctes,
        vec!["a"]
    );
    assert!(extract_fragment_stars(
        "WITH RECURSIVE a AS (SELECT * FROM b), b AS (SELECT 1) SELECT id FROM a WHERE ",
        None
    )
    .is_empty());

    let wrapped = extract_fragment_stars(",\n * FROM users", Some("SELECT id"));
    assert_eq!(
        (wrapped.len(), wrapped[0].line, wrapped[0].column),
        (1, 2, 2)
    );
    assert_eq!(span_pos(Location::empty(), (2, 5)), (2, 5));
    assert_eq!(span_pos(Location::new(3, 4), (2, 5)), (3, 4));
}
