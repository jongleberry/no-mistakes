use super::apply_conditional_view_comment;
use crate::migration::extract_migration_facts;
use crate::schema_state::{
    SchemaCoverageCategory, SchemaProvenance, SchemaRelationKind, SchemaState, SqlQualifiedName,
};
use sqlparser::ast::CommentObject;

#[test]
fn direct_apply_conditional_view_comment_records_view_gap_without_column_uncertainty() {
    let mut state = replay("CREATE TABLE public.orders (id bigint, tags text[]);");
    let at = SchemaProvenance::new("02_view_comment.sql", 4);
    apply_conditional_view_comment(
        &mut state,
        CommentObject::View,
        &SqlQualifiedName {
            schema: Some("public".into()),
            name: "ext_summary".into(),
        },
        &Some("summary".into()),
        &at,
    );
    assert!(state.relations[&("public".into(), "orders".into())]
        .coverage
        .columns
        .is_proven());
    assert_eq!(state.opaque_statements.len(), 1);
    assert_eq!(
        state.opaque_statements[0].view_kind,
        Some(SchemaRelationKind::View)
    );
}

fn replay(sql: &str) -> SchemaState {
    let facts = extract_migration_facts(sql);
    SchemaState::from_named_files(&[("01_base.sql", &facts)])
}

#[test]
fn conditional_auxiliary_comments_keep_table_columns_proven() {
    for (stmt, expected_view_kind) in [
        (
            "COMMENT ON VIEW public.order_summary IS 'summary';",
            Some(SchemaRelationKind::View),
        ),
        (
            "COMMENT ON MATERIALIZED VIEW public.order_totals IS 'totals';",
            Some(SchemaRelationKind::MaterializedView),
        ),
        ("COMMENT ON TYPE public.order_status IS 'status';", None),
        ("COMMENT ON FUNCTION public.bump_order() IS 'bump';", None),
        ("COMMENT ON SEQUENCE public.order_seq IS 'seq';", None),
    ] {
        let sql = format!(
            "CREATE TABLE public.orders (id bigint, tags text[]);
             CREATE VIEW public.order_summary AS SELECT id FROM public.orders;
             CREATE MATERIALIZED VIEW public.order_totals AS SELECT id FROM public.orders;
             CREATE TYPE public.order_status AS ENUM ('pending', 'done');
             CREATE FUNCTION public.bump_order() RETURNS void LANGUAGE sql AS $$ SELECT 1 $$;
             CREATE SEQUENCE public.order_seq;
             DO $$ BEGIN IF pg_is_in_recovery() THEN {stmt} END IF; END $$;",
        );
        let state = replay(&sql);
        let orders = state
            .relations
            .get(&("public".into(), "orders".into()))
            .expect("orders relation");
        assert!(
            orders.coverage.columns.is_proven(),
            "columns turned uncertain for: {stmt}"
        );
        assert!(
            orders.coverage.table_comments.is_proven(),
            "table_comments turned uncertain on orders for: {stmt}"
        );

        let view_gaps: Vec<_> = state
            .opaque_statements
            .iter()
            .filter(|gap| gap.view_kind.is_some())
            .collect();
        match expected_view_kind {
            Some(SchemaRelationKind::View) => {
                let view = state
                    .relations
                    .get(&("public".into(), "order_summary".into()))
                    .expect("view relation");
                assert!(!view.coverage.table_comments.is_proven(), "{stmt}");
                assert!(view.coverage.columns.is_proven(), "{stmt}");
                assert_eq!(view_gaps.len(), 1, "{view_gaps:?}");
                assert_eq!(
                    view_gaps[0].target,
                    Some(("public".into(), "order_summary".into()))
                );
            }
            Some(SchemaRelationKind::MaterializedView) => {
                let matview = state
                    .relations
                    .get(&("public".into(), "order_totals".into()))
                    .expect("matview relation");
                assert!(!matview.coverage.table_comments.is_proven(), "{stmt}");
                assert!(matview.coverage.columns.is_proven(), "{stmt}");
                assert_eq!(view_gaps.len(), 1, "{view_gaps:?}");
                assert_eq!(
                    view_gaps[0].target,
                    Some(("public".into(), "order_totals".into()))
                );
            }
            _ => {
                assert!(view_gaps.is_empty(), "{stmt}: {view_gaps:?}");
                assert!(
                    state.opaque_statements.is_empty(),
                    "non-view conditional auxiliary comment emitted gap: {:?}",
                    state.opaque_statements
                );
            }
        }
    }
}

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
