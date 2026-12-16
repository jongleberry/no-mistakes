use super::{extract_fragment_stars, parse_context};

#[test]
fn dml_union_table_reader_clause_and_token_scope_edges() {
    let cases = [
        (
            "SELECT id FROM narrow UNION TABLE wide; SELECT id FROM narrow UNION TABLE public.wide; WITH c AS (SELECT id FROM wide) SELECT id FROM narrow UNION TABLE c",
            vec![(Some("wide"), None), (Some("public.wide"), None)],
        ),
        (
            "INSERT INTO wide DEFAULT VALUES RETURNING *",
            vec![(Some("wide"), None)],
        ),
        (
            "SELECT CASE WHEN true THEN w.* END FROM wide w",
            vec![(Some("wide"), None)],
        ),
        ("SELECT * FROM wide;", vec![(Some("wide"), None)]),
        ("SELECT * FROM public.1 WHERE", vec![(Some("public"), None)]),
        (
            "SELECT * FROM ONLY (wide WHERE",
            vec![(Some("wide"), None)],
        ),
        ("SELECT * FROM wide AS 1 WHERE", vec![(Some("wide"), None)]),
        ("SELECT .* FROM wide WHERE", vec![(None, None)]),
        ("SELECT 1.a.* FROM wide WHERE", vec![(None, None)]),
        ("SELECT * FROM 1 WHERE", vec![(None, None)]),
        ("SELECT * FROM pg_catalog.1(1) WHERE", vec![(Some("pg_catalog"), None)]),
        ("SELECT * FROM fn(1) WITH x WHERE", vec![]),
        ("SELECT * FROM fn(1) AS f WHERE", vec![]),
        ("SELECT * FROM fn(1) WHERE", vec![]),
        ("SELECT ) * FROM wide WHERE", vec![]),
        ("SELECT (1) * FROM wide WHERE", vec![]),
        ("SELECT (*) FROM wide WHERE", vec![(Some("wide"), None)]),
        (
            "SELECT 1 + (*) FROM wide WHERE",
            vec![(Some("wide"), None)],
        ),
        (
            "UPDATE wide SET a = 1 RETURNING other.* WHERE",
            vec![(None, None)],
        ),
        (
            "INSERT INTO wide (id) SELECT other.* WHERE",
            vec![(None, None)],
        ),
        (
            "SELECT (SELECT other.* FROM narrow) FROM (SELECT 1) d WHERE",
            vec![(None, None)],
        ),
        ("SELECT * FROM ONLY (", vec![(None, None)]),
    ];
    for (sql, expected) in cases {
        let stars = extract_fragment_stars(sql, None);
        let actual: Vec<_> = stars
            .iter()
            .map(|s| (s.relation.as_deref(), s.within_function.as_deref()))
            .collect();
        assert_eq!(actual, expected, "sql: {sql}");
    }

    assert!(parse_context("WITH ").ctes.is_empty());
    assert!(parse_context("WITH c ").ctes.is_empty());
    assert!(extract_fragment_stars(") * FROM wide WHERE", Some("SELECT ")).is_empty());
    assert!(extract_fragment_stars("(1) * FROM wide WHERE", Some("SELECT ")).is_empty());
    assert_eq!(
        extract_fragment_stars("(*) FROM wide WHERE", Some("SELECT ")).len(),
        1
    );
    assert!(extract_fragment_stars("* FROM wide", Some("SELECT ) ")).is_empty());
}

#[test]
fn parenthesized_row_wildcard_token_fallback_edges() {
    let cases = [
        ("SELECT (w).* FROM wide w WHERE id =", vec![Some("wide")]),
        (
            "SELECT\n  ((w)).* FROM wide w WHERE id =",
            vec![Some("wide")],
        ),
        (
            "SELECT (ROW(NULL::uuid, 'label'::text)).* FROM wide w WHERE id =",
            vec![],
        ),
        (
            "SELECT (NULL::uuid, 'label'::text).* FROM wide w WHERE id =",
            vec![],
        ),
        (
            "WITH cte AS (SELECT id FROM wide) SELECT (cte).* FROM cte WHERE id =",
            vec![None],
        ),
        (
            "SELECT (unparseable !!).* FROM wide w WHERE id =",
            vec![None],
        ),
        ("SELECT ).* FROM wide w WHERE id =", vec![None]),
        ("SELECT )(w).* FROM wide w WHERE id =", vec![Some("wide")]),
        ("SELECT (make_row()).* FROM wide w WHERE id =", vec![None]),
        (
            "SELECT (w::wide).* FROM wide w WHERE id =",
            vec![Some("wide")],
        ),
        (
            "SELECT (\n  w\n).* FROM wide w WHERE id =",
            vec![Some("wide")],
        ),
    ];
    for (sql, expected) in cases {
        let stars = extract_fragment_stars(sql, None);
        let actual: Vec<_> = stars.iter().map(|s| s.relation.as_deref()).collect();
        assert_eq!(actual, expected, "sql: {sql}");
    }
    assert_eq!(
        extract_fragment_stars(".*", Some("SELECT "))
            .iter()
            .map(|s| s.relation.as_deref())
            .collect::<Vec<_>>(),
        vec![None]
    );
}

#[test]
fn column_alias_scope_levels_cover_ctes_outer_scopes_and_join_hiding() {
    use super::super::fragment_ast::types::FragmentStarKind;

    let cte_sql = "WITH c AS (SELECT 1) SELECT (x).* FROM c AS x(a), widgets AS w WHERE id =";
    let stars = extract_fragment_stars(cte_sql, None);
    let cte_level = stars
        .iter()
        .find_map(|star| match &star.kind {
            FragmentStarKind::ParenthesizedIdent {
                ident,
                scope_levels,
                ..
            } if ident == "x" => scope_levels.first(),
            _ => None,
        })
        .expect("CTE alias wildcard scope");
    assert!(cte_level.has_opaque);
    assert!(cte_level.column_aliased_relations.is_empty());
    assert!(cte_level
        .explicit_columns
        .iter()
        .any(|column| column == "a"));

    let outer_sql = "SELECT l.* FROM contacts AS address(id, renamed_addr) CROSS JOIN LATERAL (SELECT (payload).* FROM contacts AS payload) AS l WHERE ";
    let stars = extract_fragment_stars(outer_sql, None);
    let outer_levels = stars
        .iter()
        .find_map(|star| match &star.kind {
            FragmentStarKind::ParenthesizedIdent {
                ident,
                scope_levels,
                ..
            } if ident == "payload" => Some(scope_levels),
            _ => None,
        })
        .expect("outer column-alias wildcard scopes");
    assert!(outer_levels.iter().any(|level| {
        level.column_aliased_relations.iter().any(|aliased| {
            aliased.relation == "contacts" && aliased.column_aliases == ["id", "renamed_addr"]
        })
    }));

    let inner = super::tokenize("contacts AS c(id, renamed_addr) JOIN widgets AS w ON true");
    let mut joined = super::FragmentContext::default();
    super::parenthesized_join::extract(&inner, Some("j"), &mut joined);
    assert!(joined.column_aliased_relations.iter().any(|aliased| {
        aliased.relation.0 == "contacts" && aliased.relation.1.as_deref() == Some("j")
    }));

    let scope = super::OuterScope {
        column_aliased_relations: vec![
            super::FragmentColumnAliasedRelation {
                relation: ("contacts".to_string(), Some("c".to_string())),
                column_aliases: vec!["id".to_string()],
            },
            super::FragmentColumnAliasedRelation {
                relation: ("widgets".to_string(), Some("x".to_string())),
                column_aliases: vec!["id".to_string()],
            },
        ],
        ..Default::default()
    };
    let visible = super::token_scopes::join_output::visible(scope, &["c".to_string()]);
    assert_eq!(visible.column_aliased_relations.len(), 1);
    assert_eq!(visible.column_aliased_relations[0].relation.0, "widgets");
}
