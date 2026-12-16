use super::StarScope;
use crate::statements::{extract_sql_statement_facts, SqlStarScopeLevel, SqlStarTargetKind};

fn paren_stars(sql: &str) -> Vec<(String, SqlStarTargetKind)> {
    extract_sql_statement_facts(sql)
        .selects
        .into_iter()
        .flat_map(|select| select.star_projections)
        .filter(|star| {
            matches!(
                star.target_kind,
                SqlStarTargetKind::ParenthesizedIdent { .. }
            )
        })
        .map(|star| (star.relation, star.target_kind))
        .collect()
}

fn levels_of(kind: &SqlStarTargetKind) -> &[SqlStarScopeLevel] {
    match kind {
        SqlStarTargetKind::ParenthesizedIdent { scope_levels, .. } => scope_levels,
        other => panic!("expected ParenthesizedIdent, got {other:?}"),
    }
}

#[test]
fn lateral_and_nested_scopes_preserve_inner_to_outer_levels() {
    assert!(StarScope::default().is_empty());

    let lat = paren_stars(
        "SELECT l.* FROM envelopes AS e CROSS JOIN LATERAL \
         (SELECT (payload).* FROM contacts AS payload) AS l",
    );
    assert_eq!(lat.len(), 1);
    assert_eq!(lat[0].0, "contacts");
    assert_eq!(
        levels_of(&lat[0].1),
        &[
            SqlStarScopeLevel {
                relations: vec!["contacts".to_string()],
                column_aliased_relations: Vec::new(),
                explicit_columns: Vec::new(),
                has_opaque: false,
            },
            SqlStarScopeLevel {
                relations: vec!["envelopes".to_string()],
                column_aliased_relations: Vec::new(),
                explicit_columns: Vec::new(),
                has_opaque: false,
            },
        ]
    );

    let outer_alias = paren_stars(
        "SELECT l.* FROM widgets AS w CROSS JOIN LATERAL \
         (SELECT (w).* FROM contacts AS c) AS l",
    );
    assert_eq!(outer_alias[0].0, "widgets");
    assert_eq!(levels_of(&outer_alias[0].1).len(), 2);

    let multi = paren_stars(
        "SELECT a.* FROM envelopes AS e CROSS JOIN LATERAL \
         (SELECT b.* FROM widgets AS w CROSS JOIN LATERAL \
         (SELECT (payload).* FROM contacts AS c) AS b) AS a",
    );
    assert_eq!(multi[0].0, "");
    assert_eq!(
        levels_of(&multi[0].1)
            .iter()
            .flat_map(|l| l.relations.iter())
            .collect::<Vec<_>>(),
        vec!["contacts", "widgets", "envelopes"]
    );

    let non_lat_in_lat = paren_stars(
        "SELECT a.* FROM envelopes AS e CROSS JOIN LATERAL \
         (SELECT b.* FROM widgets AS w CROSS JOIN \
         (SELECT (payload).* FROM contacts AS c) AS b) AS a",
    );
    assert_eq!(
        levels_of(&non_lat_in_lat[0].1)
            .iter()
            .flat_map(|l| l.relations.iter())
            .collect::<Vec<_>>(),
        vec!["contacts", "envelopes"]
    );

    let non_lat_sibling = paren_stars(
        "SELECT l.* FROM envelopes AS e CROSS JOIN \
         (SELECT (payload).* FROM contacts AS payload) AS l",
    );
    assert_eq!(levels_of(&non_lat_sibling[0].1).len(), 1);

    let later_sibling = paren_stars(
        "SELECT l.* FROM widgets AS w CROSS JOIN LATERAL \
         (SELECT (payload).* FROM contacts AS payload) AS l CROSS JOIN envelopes AS e",
    );
    assert_eq!(levels_of(&later_sibling[0].1).len(), 2);
    assert_eq!(
        levels_of(&later_sibling[0].1)[1].relations,
        vec!["widgets".to_string()]
    );
}

#[test]
fn nested_join_aliases_and_ambiguous_matches_stay_safe() {
    let aliased_join = paren_stars(
        "SELECT l.* FROM (envelopes AS e JOIN widgets AS w ON w.id = e.id) AS j \
         CROSS JOIN LATERAL (SELECT (w).* FROM contacts AS c) AS l",
    );
    assert_eq!(aliased_join[0].0, "");
    assert_eq!(
        levels_of(&aliased_join[0].1)[1].relations,
        vec!["envelopes".to_string(), "widgets".to_string()]
    );

    let aliased_join_cols = paren_stars(
        "SELECT l.* FROM (envelopes AS e JOIN widgets AS w ON w.id = e.id) AS j(c1, c2, c3, c4) \
         CROSS JOIN LATERAL (SELECT (c2).* FROM contacts AS c) AS l",
    );
    assert_eq!(aliased_join_cols[0].0, "");
    assert!(levels_of(&aliased_join_cols[0].1)[1].has_opaque);
    assert_eq!(
        levels_of(&aliased_join_cols[0].1)[1].explicit_columns,
        vec!["c1", "c2", "c3", "c4"]
    );

    let unaliased_join = paren_stars(
        "SELECT l.* FROM (envelopes AS e JOIN widgets AS w ON w.id = e.id) \
         CROSS JOIN LATERAL (SELECT (w).* FROM contacts AS c) AS l",
    );
    assert_eq!(unaliased_join[0].0, "widgets");

    let dup_base = paren_stars("SELECT (widgets).* FROM public.widgets, other.widgets");
    assert_eq!(dup_base[0].0, "");

    let base_and_non_base =
        paren_stars("SELECT (w).* FROM widgets AS w CROSS JOIN (SELECT 1 AS a) AS w");
    assert_eq!(base_and_non_base[0].0, "");
}

#[test]
fn correlated_clauses_preserve_outer_scopes() {
    for sql in [
        "SELECT (SELECT (payload).* FROM contacts AS payload LIMIT 1) FROM envelopes AS e",
        "SELECT e.id FROM envelopes AS e WHERE (SELECT (payload).* FROM contacts AS payload LIMIT 1) IS NOT NULL",
        "SELECT e.id FROM envelopes AS e GROUP BY e.id HAVING (SELECT (payload).* FROM contacts AS payload LIMIT 1) IS NOT NULL",
        "SELECT e.id FROM envelopes AS e GROUP BY (SELECT (payload).* FROM contacts AS payload LIMIT 1)",
        "SELECT e.id FROM envelopes AS e ORDER BY (SELECT (payload).* FROM contacts AS payload LIMIT 1)",
        "SELECT l.* FROM envelopes AS e CROSS JOIN LATERAL (WITH c AS (SELECT (payload).* FROM contacts AS payload) SELECT * FROM c) AS l",
        "SELECT l.* FROM envelopes AS e CROSS JOIN LATERAL (VALUES ((SELECT (payload).* FROM contacts AS payload LIMIT 1))) AS l",
    ] {
        let stars = paren_stars(sql);
        assert_eq!(stars.len(), 1, "{sql}");
        assert_eq!(levels_of(&stars[0].1).len(), 2, "{sql}");
        assert_eq!(
            levels_of(&stars[0].1)[1].relations,
            vec!["envelopes".to_string()],
            "{sql}"
        );
    }

    let join_on = paren_stars(
        "SELECT e.id FROM envelopes AS e JOIN widgets AS w ON (SELECT (payload).* FROM contacts AS payload LIMIT 1) IS NOT NULL JOIN shadow_envelopes AS s ON true",
    );
    assert_eq!(
        levels_of(&join_on[0].1)[1].relations,
        vec!["envelopes".to_string(), "widgets".to_string()]
    );

    let limit_sub = paren_stars(
        "SELECT l.* FROM envelopes AS e CROSS JOIN LATERAL \
         (SELECT w.id FROM widgets AS w LIMIT (SELECT (payload).* FROM contacts AS payload LIMIT 1)) AS l",
    );
    assert_eq!(levels_of(&limit_sub[0].1).len(), 2);
    assert_eq!(
        levels_of(&limit_sub[0].1)[1].relations,
        vec!["envelopes".to_string()]
    );

    for sql in [
        "SELECT w.id FROM contacts AS c, widgets AS w JOIN envelopes AS e ON (SELECT (address).* FROM widgets AS address LIMIT 1) IS NOT NULL",
        "SELECT w.id FROM contacts AS c CROSS JOIN (widgets AS w JOIN envelopes AS e ON (SELECT (address).* FROM widgets AS address LIMIT 1) IS NOT NULL)",
    ] {
        let on_sub = paren_stars(sql);
        assert_eq!(
            levels_of(&on_sub[0].1)[1].relations,
            vec!["widgets".to_string(), "envelopes".to_string()],
            "{sql}"
        );
    }
}
