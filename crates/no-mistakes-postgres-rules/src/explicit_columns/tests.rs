use super::{judge, star_findings, StarPolicy};
use no_mistakes_postgres_engine::{EmbeddedSqlOptions, SchemaCatalog, SqlVerdictStatus};
use no_mistakes_postgres_sql::extract_sql_statement_facts;

fn policy(relations: &[&str]) -> StarPolicy {
    StarPolicy {
        embedded: EmbeddedSqlOptions::default(),
        max_columns: 20,
        relations: relations.iter().map(|s| s.to_ascii_lowercase()).collect(),
        whole_row_functions: Vec::new(),
        check_returning: true,
    }
}

#[test]
fn configured_relations_match_quoted_mixed_case_without_conflating_dots() {
    let catalog = SchemaCatalog::default();
    let opts = policy(&["AuditLog"]);
    let select = extract_sql_statement_facts(r#"SELECT * FROM "AuditLog";"#);
    let returning =
        extract_sql_statement_facts(r#"INSERT INTO "AuditLog" (id) VALUES (1) RETURNING *;"#);
    assert_eq!(
        star_findings(
            "q.sql",
            &select.selects[0].star_projections,
            "SELECT *",
            "reads",
            &opts,
            &catalog,
        )
        .len(),
        1
    );
    assert_eq!(
        star_findings(
            "q.sql",
            &returning.returning_stars,
            "RETURNING *",
            "returns",
            &opts,
            &catalog,
        )
        .len(),
        1
    );
    assert_eq!(
        judge("select-star", &select, &opts, &catalog).status,
        SqlVerdictStatus::Violation
    );
    assert_eq!(
        judge("returning-star", &returning, &opts, &catalog).status,
        SqlVerdictStatus::Violation
    );

    let qualified_policy = policy(&["public.items"]);
    let dotted = extract_sql_statement_facts(r#"SELECT * FROM "public.items";"#);
    assert!(star_findings(
        "q.sql",
        &dotted.selects[0].star_projections,
        "SELECT *",
        "reads",
        &qualified_policy,
        &catalog,
    )
    .is_empty());
}
