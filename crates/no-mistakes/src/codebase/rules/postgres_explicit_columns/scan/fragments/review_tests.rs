#[test]
fn incomplete_fragments_resolve_distinct_dotted_aliases_and_enclosing_scopes() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-explicit-columns/fixture/fragment-review/fragments");
    for (name, expected) in [
        ("dotted-qualified", None),
        ("dotted-alias", Some("narrow_tags")),
        ("outer-mutation", Some("entries")),
        ("hidden-join", Some("entries")),
        ("hidden-complete-join", None),
        ("on-join-subquery", Some("entries")),
        ("comma-join-subquery", Some("entries")),
        ("containing-join-output", Some("entries")),
        ("opening-join-parenthesis", Some("entries")),
        ("hidden-join-through-unaliased", Some("entries")),
        ("hidden-join-redundant-wrapper", Some("entries")),
        ("function-own-argument", Some("entries")),
        ("function-argument-in-join", Some("entries")),
        ("function-preceding-argument", Some("entries")),
    ] {
        let sql = std::fs::read_to_string(root.join(format!("{name}.sql"))).unwrap();
        let stars = super::super::fragment_parse::extract_fragment_stars(&sql, None);
        assert_eq!(stars.len(), 1, "{name}: {stars:?}");
        assert_eq!(stars[0].relation.as_deref(), expected, "{name}");
    }
    for name in [
        "shadowed-table-function.sql",
        "derived-join.sql",
        "cte-delete-select.sql",
        "visible-join-redundant-wrapper.sql",
    ] {
        let sql = std::fs::read_to_string(root.join(name)).unwrap();
        let stars = super::super::fragment_parse::extract_fragment_stars(&sql, None);
        assert!(stars.is_empty(), "{name}: {stars:?}");
    }
}

#[test]
fn incomplete_fragments_preserve_join_members_and_quoted_helper_names() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-explicit-columns/fixture/fragment-review/fragments");
    let sql = std::fs::read_to_string(root.join("correlated-join-alias.sql")).unwrap();
    let stars = super::super::fragment_parse::extract_fragment_stars(&sql, None);
    let mut relations: Vec<_> = stars
        .iter()
        .filter_map(|star| star.relation.as_deref())
        .collect();
    relations.sort_unstable();
    assert_eq!(relations, ["entries", "narrow_tags"]);

    for (name, expected) in [
        ("inner-cte-outer-join.sql", &["entries", "narrow_tags"][..]),
        ("actual-cte-outer-join.sql", &["narrow_tags"][..]),
    ] {
        let sql = std::fs::read_to_string(root.join(name)).unwrap();
        let stars = super::super::fragment_parse::extract_fragment_stars(&sql, None);
        let mut relations: Vec<_> = stars
            .iter()
            .filter_map(|star| star.relation.as_deref())
            .collect();
        relations.sort_unstable();
        assert_eq!(relations, expected, "{name}");
    }

    let sql = std::fs::read_to_string(root.join("quoted-helper.sql")).unwrap();
    let stars = super::super::fragment_parse::extract_fragment_stars(&sql, None);
    assert_eq!(stars.len(), 1, "{stars:?}");
    assert_eq!(stars[0].within_function.as_deref(), Some("Serialize"));
}

#[test]
fn correlated_fragment_star_keeps_physical_target_with_same_named_cte() {
    use super::super::fragment_parse::{extract_fragment_stars, parse_context};
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-explicit-columns/fixture/fragment-review/fragments/physical-target.sql",
    );
    let sql = std::fs::read_to_string(path).unwrap();
    let stars = extract_fragment_stars(&sql, None);
    assert_eq!(stars.len(), 1, "{stars:?}");
    assert!(!stars[0].returning);
    let ctx = parse_context(&sql);
    assert_eq!(
        super::advisory::resolved_relations(&stars[0], &ctx),
        [("entries".to_owned(), true)]
    );
}

#[test]
fn incomplete_fragments_share_cte_keys_with_successful_ast_parses() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-explicit-columns/fixture/fragment-review/fragments");
    let prefix = std::fs::read_to_string(root.join("quoted-cte-prefix.sql")).unwrap();
    let body = std::fs::read_to_string(root.join("quoted-cte-body.sql")).unwrap();
    let context = super::super::fragment_parse::parse_context(&prefix);
    let statements = no_mistakes_postgres_sql::parse::parse_postgres_sql(&body).unwrap();
    let mut stars = Vec::new();
    super::super::fragment_ast::collect_statements(&statements, false, &mut stars);
    assert_eq!(stars.len(), 3);
    assert!(stars[..2]
        .iter()
        .all(|star| context.ctes.contains(star.relation.as_ref().unwrap())));
    assert!(!context.ctes.contains(stars[2].relation.as_ref().unwrap()));
}

#[test]
fn non_recursive_cte_body_does_not_hide_same_named_physical_table() {
    use super::super::fragment_parse::{extract_fragment_stars, parse_context};

    assert!(parse_context("WITH users AS (").ctes.is_empty());
    assert_eq!(parse_context("WITH users AS (SELECT 1)").ctes, vec!["users"]);
    assert_eq!(
        parse_context("WITH RECURSIVE users AS (").ctes,
        vec!["users"]
    );
    assert_eq!(
        parse_context("WITH records AS (SELECT 1), users AS (").ctes,
        vec!["records"]
    );

    let open_body = extract_fragment_stars("WITH users AS (SELECT * FROM users", None);
    assert_eq!(open_body.len(), 1, "{open_body:?}");
    assert_eq!(open_body[0].relation.as_deref(), Some("users"));

    let closed_body = extract_fragment_stars(
        "WITH users AS (SELECT * FROM users) SELECT * FROM users WHERE ",
        None,
    );
    assert_eq!(closed_body.len(), 1, "{closed_body:?}");
    assert_eq!(closed_body[0].relation.as_deref(), Some("users"));
    assert_eq!((closed_body[0].line, closed_body[0].column), (1, 23));

    let star = super::super::fragment_ast::FragmentStar {
        returning: false,
        physical_target: false,
        qualifier: None,
        relation: Some("users".to_string()),
        within_function: None,
        line: 1,
        column: 10,
    };
    let empty: Vec<String> = Vec::new();
    // Unfinished nested CTE definitions are invalidated across opaque appends and raw holes.
    assert_eq!(
        super::super::fragment_parse::visible_ctes_for_stars(
            "SELECT id FROM (WITH users AS (SELECT id FROM users",
            ") SELECT * FROM users",
            std::slice::from_ref(&star),
            true,
        ),
        vec![empty.clone()]
    );
    assert_eq!(
        super::super::fragment_parse::visible_ctes_for_stars(
            "SELECT id FROM (WITH users AS (SELECT id FROM users WHERE TRUE sql_placeholder_1",
            ") SELECT * FROM users",
            std::slice::from_ref(&star),
            false,
        ),
        vec![empty]
    );
    // Top-level CTE definitions remain active across an opaque append inside their body.
    assert_eq!(
        super::super::fragment_parse::visible_ctes_for_stars(
            "WITH users AS (SELECT id FROM users",
            ") SELECT * FROM users",
            std::slice::from_ref(&star),
            true,
        ),
        vec![vec!["users".to_string()]]
    );
}
