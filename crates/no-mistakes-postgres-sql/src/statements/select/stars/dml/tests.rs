use super::*;
use sqlparser::dialect::{ClickHouseDialect, GenericDialect, MsSqlDialect};
use sqlparser::parser::Parser;

fn fixture(name: &str) -> String {
    std::fs::read_to_string(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-explicit-columns/fixture/deferred/sql")
            .join(name),
    )
    .unwrap()
}

#[test]
fn ast_dialect_variants_preserve_base_targets_and_skip_non_tables() {
    let before = fixture("ast-update-before.sql");
    let statements = Parser::parse_sql(&MsSqlDialect {}, &before).unwrap();
    assert_eq!(returning(&before, &statements[0]).len(), 1);
    for file in ["ast-update-nested.sql", "ast-delete-derived.sql"] {
        let sql = fixture(file);
        let statements = Parser::parse_sql(&GenericDialect {}, &sql).unwrap();
        assert!(returning(&sql, &statements[0]).is_empty(), "{file}");
    }
    let sql = fixture("ast-insert-function.sql");
    let statements = Parser::parse_sql(&ClickHouseDialect {}, &sql).unwrap();
    assert!(returning(&sql, &statements[0]).is_empty());
}

#[test]
fn explain_and_delete_ast_forms_share_the_same_projection() {
    let explain = fixture("ast-explain.sql");
    let statements = Parser::parse_sql(&GenericDialect {}, &explain).unwrap();
    assert_eq!(returning(&explain, &statements[0]).len(), 1);
    let joined = fixture("ast-update-join.sql");
    let statements = Parser::parse_sql(&GenericDialect {}, &joined).unwrap();
    assert_eq!(returning(&joined, &statements[0])[0].relation, "orders");
    let sql = fixture("peers.sql");
    let mut statements = Parser::parse_sql(&GenericDialect {}, &sql).unwrap();
    let Statement::Delete(delete) = &mut statements[3] else {
        panic!("fixture delete")
    };
    let FromTable::WithFromKeyword(tables) = &delete.from else {
        panic!("fixture FROM")
    };
    delete.from = FromTable::WithoutKeyword(tables.clone());
    assert_eq!(returning(&sql, &statements[3]).len(), 1);
    let Statement::Delete(delete) = &mut statements[3] else {
        panic!("fixture delete")
    };
    // Empty FROM is only possible in a supplied AST, never a parsed PostgreSQL statement.
    delete.from = FromTable::WithFromKeyword(Vec::new());
    assert!(returning(&sql, &statements[3]).is_empty());
}

#[test]
fn dml_returning_conflict_merge_and_from_lateral_preserve_outer_scopes() {
    use crate::statements::{extract_sql_statement_facts, SqlStarScopeLevel, SqlStarTargetKind};

    let paren_stars = |sql: &str| {
        extract_sql_statement_facts(sql)
            .selects
            .into_iter()
            .flat_map(|select| select.star_projections)
            .filter_map(|star| match star.target_kind {
                SqlStarTargetKind::ParenthesizedIdent { scope_levels, .. } => Some(scope_levels),
                _ => None,
            })
            .collect::<Vec<Vec<SqlStarScopeLevel>>>()
    };

    let upd_ret = paren_stars(
        "UPDATE envelopes AS e SET id = e.id \
         RETURNING (SELECT (payload).* FROM contacts AS payload LIMIT 1)",
    );
    assert_eq!(upd_ret[0].len(), 2);
    assert_eq!(upd_ret[0][1].relations, vec!["envelopes".to_string()]);

    let upd_set_where = paren_stars(
        "UPDATE envelopes AS e SET id = (SELECT (payload).* FROM contacts AS payload LIMIT 1) \
         FROM widgets AS w WHERE (SELECT (payload).* FROM contacts AS c LIMIT 1) IS NOT NULL",
    );
    assert_eq!(upd_set_where.len(), 2);
    for levels in &upd_set_where {
        assert_eq!(
            levels[1].relations,
            vec!["envelopes".to_string(), "widgets".to_string()]
        );
    }

    let upd_from_lat = paren_stars(
        "UPDATE contacts AS c SET id = c.id \
         FROM envelopes AS e CROSS JOIN LATERAL (SELECT (payload).* FROM widgets AS payload) AS l",
    );
    assert_eq!(upd_from_lat[0][1].relations, vec!["envelopes".to_string()]);

    let upd_unnest = paren_stars(
        "UPDATE contacts AS c SET id = c.id \
         FROM envelopes AS e, UNNEST(ARRAY[(SELECT (payload).* FROM widgets AS payload LIMIT 1)]) AS u",
    );
    assert_eq!(upd_unnest[0][1].relations, vec!["envelopes".to_string()]);

    let del = paren_stars(
        "DELETE FROM envelopes AS e USING widgets AS w \
         WHERE (SELECT (payload).* FROM contacts AS payload LIMIT 1) IS NOT NULL \
         RETURNING (SELECT (payload).* FROM contacts AS payload LIMIT 1)",
    );
    assert_eq!(del.len(), 2);
    for levels in &del {
        assert_eq!(
            levels[1].relations,
            vec!["envelopes".to_string(), "widgets".to_string()]
        );
    }

    let ins = paren_stars(
        "INSERT INTO envelopes (id) VALUES ('00000000-0000-0000-0000-000000000000') \
         ON CONFLICT (id) DO UPDATE SET id = (SELECT (excluded).* FROM widgets AS excluded LIMIT 1) \
         WHERE (SELECT (payload).* FROM contacts AS payload LIMIT 1) IS NOT NULL \
         RETURNING (SELECT (payload).* FROM contacts AS payload LIMIT 1)",
    );
    assert_eq!(ins.len(), 3);
    assert_eq!(
        ins[0][1].relations,
        vec!["envelopes".to_string(), "envelopes".to_string()]
    );
    assert_eq!(ins[2][1].relations, vec!["envelopes".to_string()]);

    let merge = paren_stars(
        "MERGE INTO envelopes AS e USING contacts AS c ON e.id = c.id \
         WHEN MATCHED AND (SELECT (payload).* FROM widgets AS payload LIMIT 1) IS NOT NULL \
         THEN UPDATE SET id = (SELECT (address).* FROM widgets AS address LIMIT 1)",
    );
    assert_eq!(merge.len(), 2);
    for levels in &merge {
        assert_eq!(
            levels[1].relations,
            vec!["envelopes".to_string(), "contacts".to_string()]
        );
    }

    let merge_unmatched = paren_stars(
        "MERGE INTO contacts AS c USING widgets AS s ON c.id = s.id \
         WHEN NOT MATCHED AND (SELECT (address).* FROM widgets AS address LIMIT 1) IS NOT NULL \
         THEN INSERT (id) VALUES (s.id) \
         WHEN NOT MATCHED BY SOURCE AND (SELECT (address).* FROM widgets AS address LIMIT 1) IS NOT NULL \
         THEN DELETE",
    );
    assert_eq!(merge_unmatched[0][1].relations, vec!["widgets".to_string()]);
    assert_eq!(
        merge_unmatched[1][1].relations,
        vec!["contacts".to_string()]
    );

    let upd_join_on = paren_stars(
        "UPDATE shadow_envelopes AS s SET id = s.id \
         FROM contacts AS c, widgets AS w JOIN envelopes AS e ON (SELECT (address).* FROM widgets AS address LIMIT 1) IS NOT NULL",
    );
    assert_eq!(
        upd_join_on[0][1].relations,
        vec!["widgets".to_string(), "envelopes".to_string()]
    );
}

#[test]
fn merge_returning_locations_cover_both_sides_of_a_bare_star() {
    use crate::statement_facts::{SqlFactSite, SqlLocationDemand};
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-explicit-columns/fixture/merge-returning/locations.sql"
    ));
    let facts = crate::statements::extract_sql_statement_facts_with_location_demand(
        sql,
        false,
        &[],
        SqlLocationDemand::Full,
    );
    let locations = facts.variant_locations.unwrap();
    let columns: Vec<_> = (0..facts.returning_stars.len())
        .map(|i| {
            locations
                .position(SqlFactSite::ReturningStar(i))
                .unwrap()
                .sql_column
        })
        .collect();
    assert_eq!(columns, [11, 11, 14, 20]);
}

#[test]
fn returning_aliases_preserve_positions_and_bare_counts() {
    use crate::statement_facts::{SqlFactSite, SqlLocationDemand};
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-explicit-columns/fixture/returning-aliases/locations.sql"
    ));
    let facts = crate::statements::extract_sql_statement_facts_with_location_demand(
        sql,
        false,
        &[],
        SqlLocationDemand::Full,
    );
    let locations = facts.variant_locations.unwrap();
    let columns: Vec<_> = (0..facts.returning_stars.len())
        .map(|i| {
            locations
                .position(SqlFactSite::ReturningStar(i))
                .unwrap()
                .sql_column
        })
        .collect();
    assert_eq!(columns, [11, 11, 14, 21, 28, 42, 37, 51]);
}
