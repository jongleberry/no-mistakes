use super::super::{replay_gaps_in_scope, static_projection, supplement_from_value};
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaCoverageCategory, SchemaState};

fn state(sql: &str) -> SchemaState {
    let facts = extract_migration_facts(sql);
    SchemaState::from_named_files(&[("01.sql", &facts)])
}

#[test]
fn replay_gaps_include_relation_coverage_without_an_opaque_statement() {
    let state = state(
        "CREATE SEQUENCE public.account_ids; CREATE TABLE public.accounts (id integer DEFAULT nextval('public.account_ids')); DROP SEQUENCE public.account_ids CASCADE;",
    );
    assert!(state.opaque_statements.is_empty());

    let gaps = replay_gaps_in_scope(&state, Some("public"));
    assert!(gaps.iter().any(|gap| {
        gap.reason.contains("DROP SEQUENCE CASCADE")
            && gap.target.as_ref() == Some(&("public".into(), "accounts".into()))
            && gap.categories == [SchemaCoverageCategory::Columns]
    }));
}

#[test]
fn replay_gaps_and_static_coverage_keep_out_of_scope_targets() {
    let state = state(
        "CREATE TABLE public.accounts (id integer); CREATE TABLE audit.notes (id integer); ALTER TABLE audit.notes DISABLE RULE noop;",
    );

    assert!(replay_gaps_in_scope(&state, Some("public")).is_empty());
    assert!(!replay_gaps_in_scope(&state, Some("audit")).is_empty());
    assert!(!replay_gaps_in_scope(&state, None).is_empty());
    assert_eq!(
        static_projection(&state, Some("public"))
            .unwrap()
            .coverage(),
        crate::CatalogCoverage::Complete
    );
}

#[test]
fn replay_gaps_ignore_view_output_type_coverage_not_projected_as_columns() {
    let state = state(
        "CREATE TABLE public.accounts (id integer); CREATE VIEW public.account_ids AS SELECT id FROM public.accounts;",
    );

    assert!(replay_gaps_in_scope(&state, Some("public")).is_empty());
    assert_eq!(
        static_projection(&state, Some("public"))
            .unwrap()
            .coverage(),
        crate::CatalogCoverage::Complete
    );
}

#[test]
fn replay_gaps_keep_view_output_coverage_when_the_view_is_not_projected() {
    let state = state(
        "CREATE TABLE public.accounts (id integer); CREATE VIEW public.account_ids AS SELECT abs(id) AS id FROM accounts;",
    );

    let gaps = replay_gaps_in_scope(&state, Some("public"));
    assert!(gaps.iter().any(|gap| {
        gap.target.as_ref() == Some(&("public".into(), "account_ids".into()))
            && gap.categories == [SchemaCoverageCategory::Columns]
    }));
    assert_eq!(
        static_projection(&state, Some("public"))
            .unwrap()
            .coverage(),
        crate::CatalogCoverage::Partial
    );
}

#[test]
fn catalogued_views_resolve_their_unprojected_column_gap() {
    let state = state(
        "CREATE TABLE public.accounts (id integer); CREATE VIEW public.account_ids AS SELECT abs(id) AS id FROM accounts;",
    );
    let gaps = replay_gaps_in_scope(&state, Some("public"));
    assert!(!gaps.is_empty());
    let supplement = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "accounts": {
                    "columns": {
                        "id": { "dataType": "integer", "nullable": true, "ordinalPosition": 1 }
                    }
                }
            },
            "views": {
                "account_ids": {
                    "definition": "SELECT abs(id) AS id FROM accounts",
                    "materialized": false
                }
            }
        }),
    )
    .unwrap();

    assert!(gaps.iter().all(|gap| supplement.resolves_statement(gap)));
}

#[test]
fn unresolved_statement_strips_supplement_resolved_categories() {
    let state = state(
        r#"CREATE TABLE public.accounts (id integer, "displayName" text, status public.order_status); DROP TYPE IF EXISTS public.order_status CASCADE;"#,
    );
    let gaps = replay_gaps_in_scope(&state, Some("public"));
    assert_eq!(gaps.len(), 1);
    assert!(gaps[0]
        .categories
        .contains(&SchemaCoverageCategory::Columns));
    assert!(gaps[0].categories.contains(&SchemaCoverageCategory::Rls));

    let partial_rls_catalog = serde_json::json!({
        "formatVersion": 2,
        "coverage": "complete",
        "schema": "public",
        "tables": {
            "accounts": {
                "columns": {
                    "id": { "dataType": "integer", "nullable": true, "ordinalPosition": 1 },
                    "displayName": { "dataType": "text", "nullable": true, "ordinalPosition": 2 },
                    "status": { "dataType": "public.order_status", "nullable": true, "ordinalPosition": 3 }
                }
            }
        }
    });
    let supplement = supplement_from_value(&state, Some("public"), partial_rls_catalog).unwrap();
    let remaining = supplement.unresolved_statement(&gaps[0]).unwrap();
    assert_eq!(remaining.categories, vec![SchemaCoverageCategory::Rls]);
    assert!(supplement.has_complete_category(SchemaCoverageCategory::Columns));
    assert!(!supplement.has_complete_category(SchemaCoverageCategory::Rls));

    let full_catalog = serde_json::json!({
        "formatVersion": 2,
        "coverage": "complete",
        "schema": "public",
        "tables": {
            "accounts": {
                "columns": {
                    "id": { "dataType": "integer", "nullable": true, "ordinalPosition": 1 },
                    "displayName": { "dataType": "text", "nullable": true, "ordinalPosition": 2 },
                    "status": { "dataType": "public.order_status", "nullable": true, "ordinalPosition": 3 }
                },
                "rowSecurity": { "enabled": false, "forced": false, "policies": {} }
            }
        }
    });
    let full_supplement = supplement_from_value(&state, Some("public"), full_catalog).unwrap();
    assert!(full_supplement.unresolved_statement(&gaps[0]).is_none());
}
