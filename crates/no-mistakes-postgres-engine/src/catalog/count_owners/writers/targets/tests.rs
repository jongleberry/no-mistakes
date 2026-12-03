use super::record;
use crate::catalog::count_owners::writers::{WriteEffect, WriterCounts};
use crate::catalog::{CatalogTriggerWrite, SchemaCatalog, TriggerEvent};

#[test]
fn qualified_and_bare_partition_leaf_writes_share_one_counter() {
    let catalog = SchemaCatalog::from_json(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/catalog-logical-scope/with-local-leaf/schema.json"
    )))
    .unwrap();
    let leaf = catalog.relation("badleaf").unwrap();
    assert!(leaf.partition_of.is_some());
    let mut counts = WriterCounts {
        exact: Default::default(),
        entire_table: Default::default(),
    };
    let mut effect = WriteEffect {
        write: CatalogTriggerWrite {
            relation: "catalog_demo.badleaf".into(),
            event: TriggerEvent::Update,
            columns: vec!["email".into()],
        },
        only: false,
    };
    assert!(record(&catalog, &mut counts, &effect).is_ok());
    assert!(counts.has_one(&leaf.name, "email"));
    assert!(counts.has_one("parent_accounts", "email"));
    effect.write.relation = "badleaf".into();
    assert!(record(&catalog, &mut counts, &effect).is_ok());
    assert!(!counts.has_one(&leaf.name, "email"));
    assert!(!counts.has_one("parent_accounts", "email"));
}

fn edge_catalog() -> SchemaCatalog {
    SchemaCatalog::from_json(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-table-shape/fixture/count-owners/indirect-edges.json"
    )))
    .unwrap()
}

fn update_effect(relation: &str, columns: &[&str], only: bool) -> WriteEffect {
    WriteEffect {
        write: CatalogTriggerWrite {
            relation: relation.into(),
            event: TriggerEvent::Update,
            columns: columns.iter().map(|c| (*c).into()).collect(),
        },
        only,
    }
}

#[test]
fn views_resolve_wildcards_three_part_columns_and_only() {
    let catalog = edge_catalog();
    for (view, col) in [
        ("public.alias_star", "live_count"),
        ("public.qualified_star", "live_count"),
        ("public.three_part_col", "live_count"),
        ("public.via_pure_gate_view", "live_count"),
        ("public.via_unnest_gate_view", "live_count"),
        ("public.via_mat_gate_view", "live_count"),
    ] {
        let mut counts = WriterCounts {
            exact: Default::default(),
            entire_table: Default::default(),
        };
        assert!(record(&catalog, &mut counts, &update_effect(view, &[col], false)).is_ok());
        assert!(counts.has_one("projects", "live_count"), "{view}");
    }
    let mut counts = WriterCounts {
        exact: Default::default(),
        entire_table: Default::default(),
    };
    assert!(record(
        &catalog,
        &mut counts,
        &update_effect("public.only_base_view", &["live_count"], false),
    )
    .is_ok());
    assert!(counts.has_one("parent_base", "live_count"));
    assert!(!counts.has_one("child_a", "live_count"));
}

#[test]
fn diamond_inheritance_counts_one_write_per_statement() {
    let catalog = edge_catalog();
    let mut counts = WriterCounts {
        exact: Default::default(),
        entire_table: Default::default(),
    };
    assert!(record(
        &catalog,
        &mut counts,
        &update_effect("public.parent_base", &["live_count"], false),
    )
    .is_ok());
    assert!(counts.has_one("diamond_leaf", "live_count"));
    let mut cross = WriterCounts {
        exact: Default::default(),
        entire_table: Default::default(),
    };
    assert!(record(
        &catalog,
        &mut cross,
        &update_effect("public.child_b", &["live_count"], false),
    )
    .is_ok());
    assert!(cross.has_one("child_b", "live_count"));
    assert!(record(
        &catalog,
        &mut cross,
        &update_effect("public.child_a", &["live_count"], false),
    )
    .is_ok());
    assert!(!cross.has_one("child_b", "live_count"));
}

#[test]
fn inheritance_child_writes_count_against_parent_counter() {
    let catalog = edge_catalog();
    let mut counts = WriterCounts {
        exact: Default::default(),
        entire_table: Default::default(),
    };
    assert!(record(
        &catalog,
        &mut counts,
        &update_effect("public.parent_base", &["live_count"], true),
    )
    .is_ok());
    assert!(counts.has_one("parent_base", "live_count"));
    assert!(record(
        &catalog,
        &mut counts,
        &update_effect("public.diamond_leaf", &["live_count"], true),
    )
    .is_ok());
    assert!(!counts.has_one("parent_base", "live_count"));
    assert!(counts.has_one("child_a", "live_count"));
    assert!(counts.has_one("child_b", "live_count"));
    assert!(record(
        &catalog,
        &mut counts,
        &update_effect("public.orphan_child", &["live_count"], false),
    )
    .unwrap_err()
    .contains("unresolved parent"));
}

#[test]
fn unprovable_views_and_unresolved_targets_report_errors() {
    let catalog = edge_catalog();
    let mut counts = WriterCounts {
        exact: Default::default(),
        entire_table: Default::default(),
    };
    assert!(record(
        &catalog,
        &mut counts,
        &update_effect("public.cycle_a", &["live_count"], false),
    )
    .unwrap_err()
    .contains("cyclic view"));
    assert!(record(
        &catalog,
        &mut counts,
        &update_effect("public.orphan_leaf", &["live_count"], false),
    )
    .unwrap_err()
    .contains("unresolved parent"));
    assert!(record(
        &catalog,
        &mut counts,
        &update_effect("missing_unqualified", &["live_count"], false),
    )
    .unwrap_err()
    .contains("unresolved relation"));
    for (view, col) in [
        ("public.dup_col_view", "dup"),
        ("public.missing_col_view", "live_count"),
        ("public.bad_star_view", "live_count"),
        ("public.database_star_view", "live_count"),
        ("public.implicit_schema_star_view", "live_count"),
        ("public.implicit_schema_column_view", "live_count"),
        ("public.unnamed_computed_view", "live_count"),
        ("public.union_view", "live_count"),
        ("public.distinct_view", "live_count"),
        ("public.grouped_view", "live_count"),
        ("public.limited_view", "live_count"),
        ("public.cte_view", "live_count"),
        ("public.derived_view", "live_count"),
        ("public.sampled_view", "live_count"),
        ("public.renamed_alias_view", "a"),
        ("public.fn_where_view", "live_count"),
        ("public.table_fn_where_view", "live_count"),
        ("public.via_gate_view", "live_count"),
        ("public.via_cycle_gate_view", "live_count"),
        ("public.via_unknown_read_view", "live_count"),
        ("public.broken_view", "live_count"),
        ("public.no_from_view", "live_count"),
    ] {
        assert!(
            record(&catalog, &mut counts, &update_effect(view, &[col], false)).is_err(),
            "{view}"
        );
    }
}
