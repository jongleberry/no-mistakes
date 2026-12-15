use super::retire_view_comment_gaps;
use super::tests::replay;
use crate::migration::extract_migration_facts;
use crate::schema_state::{SchemaCoverageCategory, SchemaRelationKind, SchemaState};

#[test]
fn conditional_missing_and_unknown_path_auxiliary_comments_flag_only_views() {
    for (stmt, expected_kind) in [
        (
            "COMMENT ON VIEW external_summary IS 'ext';",
            Some(SchemaRelationKind::View),
        ),
        (
            "COMMENT ON MATERIALIZED VIEW external_totals IS 'ext';",
            Some(SchemaRelationKind::MaterializedView),
        ),
        ("COMMENT ON TYPE ext_status IS 'ext';", None),
        ("COMMENT ON FUNCTION ext_fn() IS 'ext';", None),
        ("COMMENT ON SEQUENCE ext_seq IS 'ext';", None),
    ] {
        let conditional_sql = format!(
            "CREATE TABLE public.orders (id bigint, tags text[]);
             DO $$ BEGIN IF pg_is_in_recovery() THEN {stmt} END IF; END $$;",
        );
        let cond_state = replay(&conditional_sql);
        let cond_orders = &cond_state.relations[&("public".into(), "orders".into())];
        assert!(cond_orders.coverage.columns.is_proven(), "{stmt}");
        if let Some(kind) = expected_kind {
            assert!(
                cond_state.opaque_statements.iter().any(|gap| {
                    gap.view_kind == Some(kind)
                        && gap.categories == vec![SchemaCoverageCategory::TableComments]
                }),
                "{stmt}: {:?}",
                cond_state.opaque_statements
            );
        } else {
            assert!(
                cond_state.opaque_statements.is_empty(),
                "{stmt}: {:?}",
                cond_state.opaque_statements
            );
        }

        let unknown_path_sql = format!(
            "CREATE TABLE public.orders (id bigint, tags text[]);
             SET search_path TO public;
             DO $$ BEGIN IF pg_is_in_recovery() THEN SET search_path TO audit; END IF; END $$;
             {stmt}",
        );
        let path_state = replay(&unknown_path_sql);
        let path_orders = &path_state.relations[&("public".into(), "orders".into())];
        assert!(path_orders.coverage.columns.is_proven(), "{stmt}");
        if let Some(kind) = expected_kind {
            assert!(
                path_state.opaque_statements.iter().any(|gap| {
                    gap.view_kind == Some(kind)
                        && gap.categories == vec![SchemaCoverageCategory::TableComments]
                }),
                "{stmt}: {:?}",
                path_state.opaque_statements
            );
        } else {
            assert!(
                path_state.opaque_statements.is_empty(),
                "{stmt}: {:?}",
                path_state.opaque_statements
            );
        }
    }
}

#[test]
fn later_conditional_and_definitive_view_comments_update_gaps() {
    let base = extract_migration_facts(
        "CREATE VIEW public.v AS SELECT 1 AS id;
         COMMENT ON VIEW public.v IS 'initial';",
    );
    let change = extract_migration_facts(
        "DO $$ BEGIN IF pg_is_in_recovery() THEN COMMENT ON VIEW public.v IS 'changed'; END IF; END $$;",
    );
    let clear = extract_migration_facts(
        "DO $$ BEGIN IF pg_is_in_recovery() THEN COMMENT ON VIEW public.v IS NULL; END IF; END $$;",
    );
    let conditional_state = SchemaState::from_named_files(&[
        ("01_base.sql", &base),
        ("02_change.sql", &change),
        ("03_clear.sql", &clear),
    ]);
    let files: Vec<&str> = conditional_state
        .opaque_statements
        .iter()
        .filter(|gap| {
            gap.target == Some(("public".into(), "v".into()))
                && gap.view_kind == Some(SchemaRelationKind::View)
        })
        .map(|gap| gap.file.as_str())
        .collect();
    assert_eq!(files, vec!["02_change.sql", "03_clear.sql"]);

    let settle = extract_migration_facts("COMMENT ON VIEW public.v IS 'settled';");
    let settled = SchemaState::from_named_files(&[
        ("01_base.sql", &base),
        ("02_change.sql", &change),
        ("03_clear.sql", &clear),
        ("04_settle.sql", &settle),
    ]);
    assert!(settled.relations[&("public".into(), "v".into())]
        .coverage
        .table_comments
        .is_proven());
    assert!(settled.opaque_statements.is_empty());
}

#[test]
fn settled_view_comment_followed_by_missing_index_drop_cascade_does_not_underflow() {
    let base = extract_migration_facts("CREATE VIEW public.v AS SELECT 1 AS id;");
    let cond = extract_migration_facts(
        "DO $$ BEGIN IF pg_is_in_recovery() THEN COMMENT ON VIEW public.v IS 'tmp'; END IF; END $$;",
    );
    let mut direct =
        SchemaState::from_named_files(&[("01_base.sql", &base), ("02_cond.sql", &cond)]);
    assert_eq!(direct.opaque_statements.len(), 1);
    retire_view_comment_gaps(&mut direct, &("public".into(), "v".into()));
    assert!(direct.opaque_statements.is_empty());

    let settle = extract_migration_facts(
        "COMMENT ON VIEW public.v IS 'settled';
         DROP INDEX IF EXISTS public.missing_idx CASCADE;",
    );
    let state = SchemaState::from_named_files(&[
        ("01_base.sql", &base),
        ("02_cond.sql", &cond),
        ("03_settle_and_drop.sql", &settle),
    ]);
    assert!(state.relations[&("public".into(), "v".into())]
        .coverage
        .table_comments
        .is_proven());
    assert!(state.opaque_statements.is_empty());
}
