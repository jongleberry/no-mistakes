use super::apply_conditional_view_comment;
use crate::migration::extract_migration_facts;
use crate::schema_state::{SchemaProvenance, SchemaRelationKind, SchemaState, SqlQualifiedName};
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

pub(super) fn replay(sql: &str) -> SchemaState {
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
