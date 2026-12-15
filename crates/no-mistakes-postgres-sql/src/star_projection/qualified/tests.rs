use super::{classify_qualified_wildcard, QualifiedWildcardTarget};
use crate::parse::parse_postgres_sql;
use crate::star_projection::narrowed_ctes;
use sqlparser::ast::{SelectItem, SetExpr, Statement};

fn first_qualified_kind(sql: &str) -> sqlparser::ast::SelectItemQualifiedWildcardKind {
    let mut statements = parse_postgres_sql(sql).expect("valid SQL");
    let Statement::Query(query) = statements.pop().expect("query") else {
        panic!("expected query");
    };
    let SetExpr::Select(select) = *query.body else {
        panic!("expected select");
    };
    let SelectItem::QualifiedWildcard(kind, _) = select.projection.into_iter().next().unwrap()
    else {
        panic!("expected qualified wildcard");
    };
    kind
}

#[test]
fn classifies_object_names_parenthesized_idents_fixed_rows_and_other_exprs() {
    assert!(matches!(
        classify_qualified_wildcard(&first_qualified_kind("SELECT w.* FROM widgets w")),
        QualifiedWildcardTarget::ObjectName(_)
    ));
    assert!(matches!(
        classify_qualified_wildcard(&first_qualified_kind("SELECT (w).* FROM widgets w")),
        QualifiedWildcardTarget::ParenthesizedIdent(ident) if ident.value == "w"
    ));
    assert!(matches!(
        classify_qualified_wildcard(&first_qualified_kind("SELECT ((w)).* FROM widgets w")),
        QualifiedWildcardTarget::ParenthesizedIdent(ident) if ident.value == "w"
    ));
    assert!(matches!(
        classify_qualified_wildcard(&first_qualified_kind(
            "SELECT (ROW(NULL::uuid, 'label'::text)).*"
        )),
        QualifiedWildcardTarget::FixedRow(_)
    ));
    assert!(matches!(
        classify_qualified_wildcard(&first_qualified_kind(
            "SELECT (NULL::uuid, 'label'::text).*"
        )),
        QualifiedWildcardTarget::FixedRow(_)
    ));
    assert!(matches!(
        classify_qualified_wildcard(&first_qualified_kind(
            "SELECT (w::widgets).* FROM widgets w"
        )),
        QualifiedWildcardTarget::StaticCast { type_name, .. } if type_name.to_string() == "widgets"
    ));
    assert!(matches!(
        classify_qualified_wildcard(&first_qualified_kind(
            "SELECT (CAST(w AS public.widgets)).* FROM widgets w"
        )),
        QualifiedWildcardTarget::StaticCast { type_name, .. } if type_name.to_string() == "public.widgets"
    ));
    assert!(matches!(
        classify_qualified_wildcard(&first_qualified_kind(
            "SELECT (w::widgets[]).* FROM widgets w"
        )),
        QualifiedWildcardTarget::OtherExpr(_)
    ));
    assert!(matches!(
        classify_qualified_wildcard(&first_qualified_kind("SELECT (ROW(w.*)).* FROM widgets w")),
        QualifiedWildcardTarget::OtherExpr(_)
    ));
    assert!(matches!(
        classify_qualified_wildcard(&first_qualified_kind("SELECT (make_row()).*")),
        QualifiedWildcardTarget::OtherExpr(_)
    ));
    assert!(matches!(
        classify_qualified_wildcard(&first_qualified_kind("SELECT (row(a => 1)).*")),
        QualifiedWildcardTarget::OtherExpr(_)
    ));
    assert!(matches!(
        classify_qualified_wildcard(&first_qualified_kind(
            "SELECT (row(1) FILTER (WHERE true)).*"
        )),
        QualifiedWildcardTarget::OtherExpr(_)
    ));
}

#[test]
fn narrowed_ctes_distinguish_relation_rows_from_fixed_rows() {
    let variable_arm = parse_postgres_sql(
        "WITH seed AS (SELECT * FROM widgets), forwarded AS (SELECT (seed).* FROM seed UNION ALL SELECT (w).* FROM widgets AS w) SELECT id FROM forwarded",
    )
    .unwrap();
    let Statement::Query(query) = &variable_arm[0] else {
        panic!("expected query");
    };
    let narrowed = narrowed_ctes(query, true, &[]);
    assert!(narrowed.contains("seed"));
    assert!(narrowed.contains("forwarded"));

    let fixed_arm = parse_postgres_sql(
        "WITH seed AS (SELECT * FROM widgets), forwarded AS (SELECT seed.* FROM seed UNION ALL SELECT (ROW(NULL::uuid, 'label'::text)).*) SELECT id FROM forwarded",
    )
    .unwrap();
    let Statement::Query(query) = &fixed_arm[0] else {
        panic!("expected query");
    };
    let narrowed = narrowed_ctes(query, true, &[]);
    assert!(!narrowed.contains("seed"));

    for fixed_sql in [
        "WITH seed AS (SELECT * FROM widgets), forwarded AS (SELECT seed.* FROM seed UNION ALL SELECT (address).* FROM contacts AS c) SELECT id FROM forwarded",
        "WITH seed AS (SELECT * FROM widgets), forwarded AS (SELECT seed.* FROM seed UNION ALL SELECT (NULL::widgets).*) SELECT id FROM forwarded",
        "WITH seed AS (SELECT * FROM widgets), forwarded AS (SELECT seed.* FROM seed UNION ALL SELECT (make_row()).*) SELECT id FROM forwarded",
    ] {
        let parsed = parse_postgres_sql(fixed_sql).unwrap();
        let Statement::Query(q) = &parsed[0] else {
            panic!("expected query");
        };
        assert!(!narrowed_ctes(q, true, &[]).contains("seed"), "{fixed_sql}");
    }

    for var_sql in [
        "WITH seed AS (SELECT * FROM widgets), forwarded AS (SELECT seed.* FROM seed UNION ALL SELECT (widgets).* FROM widgets) SELECT id FROM forwarded",
        "WITH seed AS (SELECT * FROM widgets), forwarded AS (SELECT seed.* FROM seed UNION ALL SELECT (d).* FROM (SELECT * FROM widgets) AS d) SELECT id FROM forwarded",
        "WITH seed AS (SELECT * FROM widgets), forwarded AS (SELECT seed.* FROM seed UNION ALL SELECT (w).* FROM (widgets AS w JOIN contacts AS c ON true)) SELECT id FROM forwarded",
        "WITH seed AS (SELECT * FROM widgets), forwarded AS (SELECT seed.* FROM seed UNION ALL SELECT (j).* FROM (widgets AS w JOIN contacts AS c ON true) AS j) SELECT id FROM forwarded",
    ] {
        let parsed = parse_postgres_sql(var_sql).unwrap();
        let Statement::Query(q) = &parsed[0] else {
            panic!("expected query");
        };
        assert!(narrowed_ctes(q, true, &[]).contains("seed"), "{var_sql}");
    }

    let uses_derived =
        parse_postgres_sql("SELECT (d).* FROM (SELECT * FROM widgets) AS d").unwrap();
    let Statement::Query(query) = &uses_derived[0] else {
        panic!("expected query");
    };
    let SetExpr::Select(select) = query.body.as_ref() else {
        panic!("expected select");
    };
    let uses = crate::star_projection::WholeRowUses::for_derived(select, false, &[]).unwrap();
    let sql = "WITH seed AS (SELECT * FROM widgets) SELECT (seed).*, (w).*, (ROW(NULL::uuid, 'label'::text)).*, (ROW(w.*)).* FROM widgets AS w";
    let facts = crate::statements::extract_sql_statement_facts_with_location_demand(
        sql,
        false,
        &[],
        crate::statement_facts::SqlLocationDemand::Full,
    );
    assert!(facts.variant_locations.is_some());
    assert!(facts
        .selects
        .iter()
        .any(|s| s.star_projections.iter().any(|p| p.relation == "widgets")));
    assert!(!uses.narrows_derived(&select.from[0].relation));
}
