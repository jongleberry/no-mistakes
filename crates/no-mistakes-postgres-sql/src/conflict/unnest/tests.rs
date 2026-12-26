use super::{expand_select_list, format_unnest_positions, unnest_position_label, SelectExpansion};
use crate::conflict::{analyze_conflict_inserts, SqlInsertSourceShape};
use crate::parse_postgres_sql;
use sqlparser::ast::Statement;

fn shape(sql: &str) -> SqlInsertSourceShape {
    analyze_conflict_inserts(sql)
        .unwrap_or_else(|error| panic!("{sql}: {error:#}"))
        .remove(0)
        .source
}

#[test]
fn expands_single_unnest_star_with_one_dim_scalar_arrays() {
    let unaliased = shape(
        "INSERT INTO shipment_parts (shipment_id, revision, part_id, state) \
         SELECT * FROM unnest($1::uuid[], $2::integer[], $3::text[], $4::jsonb[]) \
         ORDER BY 1, 2, 3 ON CONFLICT (shipment_id, revision, part_id) DO NOTHING",
    );
    assert!(!unaliased.unexpanded_wildcard);
    assert_eq!(
        unaliased.select_list.as_deref(),
        Some(
            [
                "\"__nm_unnest_pos_1\"",
                "\"__nm_unnest_pos_2\"",
                "\"__nm_unnest_pos_3\"",
                "\"__nm_unnest_pos_4\"",
            ]
            .map(str::to_string)
            .as_slice()
        )
    );
    assert_eq!(
        unaliased.projections.as_ref().unwrap().get("shipment_id"),
        Some(&"\"__nm_unnest_pos_1\"".to_string())
    );
    assert_eq!(unnest_position_label("\"__nm_unnest_pos_2\""), Some("2"));
    assert_eq!(format_unnest_positions("\"__nm_unnest_pos_3\""), "3");
    assert_eq!(
        format_unnest_positions("lower(\"__nm_unnest_pos_2\")"),
        "lower(column 2)"
    );
    assert_eq!(
        format_unnest_positions("lower(\"__nm_unnest_pos_2"),
        "lower(\"__nm_unnest_pos_2"
    );

    let aliased = shape(
        "INSERT INTO shipment_parts (shipment_id, revision) \
         SELECT * FROM unnest($1::uuid[], $2::integer[]) AS s(shipment_id, revision) \
         ORDER BY 1, 2 ON CONFLICT (shipment_id, revision) DO NOTHING",
    );
    assert!(!aliased.unexpanded_wildcard);
    assert_eq!(
        aliased.select_list.as_deref(),
        Some(
            ["s.shipment_id", "s.revision"]
                .map(str::to_string)
                .as_slice()
        )
    );

    let qualified = shape(
        "INSERT INTO shipment_parts (shipment_id, revision) \
         SELECT s.* FROM unnest($1::uuid[], $2::integer[]) AS s(shipment_id, revision) \
         ORDER BY s.shipment_id, s.revision ON CONFLICT (shipment_id, revision) DO NOTHING",
    );
    assert!(!qualified.unexpanded_wildcard);
    assert_eq!(qualified.select_list, aliased.select_list);

    let partial_alias = shape(
        "INSERT INTO shipment_parts (shipment_id, revision) \
         SELECT * FROM unnest($1::uuid[], $2::integer[]) AS s(shipment_id) \
         ORDER BY s.shipment_id, s.unnest ON CONFLICT (shipment_id, revision) DO NOTHING",
    );
    assert_eq!(
        partial_alias.select_list.as_deref(),
        Some(["s.shipment_id", "s.unnest"].map(str::to_string).as_slice())
    );

    let partial_ambiguous = shape(
        "INSERT INTO shipment_parts (shipment_id, revision, part_id) \
         SELECT * FROM unnest($1::uuid[], $2::integer[], $3::uuid[]) AS s(shipment_id) \
         ORDER BY 1, 2, 3 ON CONFLICT (shipment_id, revision, part_id) DO NOTHING",
    );
    assert_eq!(
        partial_ambiguous.select_list.as_deref(),
        Some(
            [
                "s.shipment_id",
                "\"__nm_unnest_pos_2\"",
                "\"__nm_unnest_pos_3\"",
            ]
            .map(str::to_string)
            .as_slice()
        )
    );

    let partial_collides_default = shape(
        "INSERT INTO shipment_parts (shipment_id, revision) \
         SELECT * FROM unnest($1::uuid[], $2::integer[]) AS s(unnest) \
         ORDER BY 1, 2 ON CONFLICT (shipment_id, revision) DO NOTHING",
    );
    assert_eq!(
        partial_collides_default.select_list.as_deref(),
        Some(
            ["s.unnest", "\"__nm_unnest_pos_2\""]
                .map(str::to_string)
                .as_slice()
        )
    );

    let single_unaliased = shape(
        "INSERT INTO items (id) SELECT * FROM unnest($1::uuid[]) ORDER BY 1 ON CONFLICT (id) DO NOTHING",
    );
    assert_eq!(
        single_unaliased.select_list.as_deref(),
        Some(["unnest.unnest".to_string()].as_slice())
    );

    let single_aliased = shape(
        "INSERT INTO items (id) SELECT * FROM unnest($1::uuid[]) AS s ORDER BY 1 ON CONFLICT (id) DO NOTHING",
    );
    assert_eq!(
        single_aliased.select_list.as_deref(),
        Some(["s.s".to_string()].as_slice())
    );

    let qualified_builtin = shape(
        "INSERT INTO items (id) SELECT * FROM pg_catalog.unnest(ARRAY[1, 2]) ORDER BY 1 ON CONFLICT (id) DO NOTHING",
    );
    assert_eq!(
        qualified_builtin.select_list.as_deref(),
        Some(["unnest.unnest".to_string()].as_slice())
    );

    let typed_string = shape(
        "INSERT INTO items (id) SELECT * FROM unnest(uuid[] '{a}') ORDER BY 1 ON CONFLICT (id) DO NOTHING",
    );
    assert_eq!(
        typed_string.select_list.as_deref(),
        Some(["unnest.unnest".to_string()].as_slice())
    );

    let nested_cast = shape(
        "INSERT INTO items (id) SELECT * FROM unnest(($1::uuid[])) ORDER BY 1 ON CONFLICT (id) DO NOTHING",
    );
    assert_eq!(
        nested_cast.select_list.as_deref(),
        Some(["unnest.unnest".to_string()].as_slice())
    );
}

#[test]
fn leaves_mismatched_column_count_and_missing_insert_columns_mapped_without_wildcard_flag() {
    let mismatch = shape(
        "INSERT INTO shipment_parts (shipment_id, revision, part_id, state) \
         SELECT * FROM unnest($1::uuid[], $2::integer[], $3::uuid[]) \
         ORDER BY 1, 2, 3 ON CONFLICT (shipment_id, revision, part_id) DO NOTHING",
    );
    assert!(!mismatch.unexpanded_wildcard);
    assert!(mismatch.select_list.is_some());
    assert_eq!(mismatch.projections, None);

    let no_cols = shape(
        "INSERT INTO shipment_parts SELECT * FROM unnest($1::uuid[], $2::integer[]) \
         ORDER BY 1, 2 ON CONFLICT (shipment_id, revision) DO NOTHING",
    );
    assert!(!no_cols.unexpanded_wildcard);
    assert!(no_cols.select_list.is_some());
    assert_eq!(no_cols.projections, None);
}

#[test]
fn marks_unexpandable_wildcards() {
    for sql in [
        "INSERT INTO t (a, b) SELECT * FROM unnest($1::uuid[]) AS x(a) CROSS JOIN unnest($2::uuid[]) AS y(b) ON CONFLICT (a, b) DO NOTHING",
        "INSERT INTO t (a, b) SELECT * FROM unnest($1::uuid[]), unnest($2::uuid[]) ON CONFLICT (a, b) DO NOTHING",
        "INSERT INTO t (a) SELECT * FROM pending_items ON CONFLICT (a) DO NOTHING",
        "INSERT INTO t (a) SELECT *, 1 FROM unnest($1::uuid[]) ON CONFLICT (a) DO NOTHING",
        "INSERT INTO t (a) SELECT other.* FROM unnest($1::uuid[]) AS s(a) ON CONFLICT (a) DO NOTHING",
        "INSERT INTO t (a) SELECT a.b.* FROM unnest($1::uuid[]) AS s(a) ON CONFLICT (a) DO NOTHING",
        "INSERT INTO t (a) SELECT (row(1)).* FROM unnest($1::uuid[]) ON CONFLICT (a) DO NOTHING",
        "INSERT INTO t (a) SELECT * FROM unnest($1::uuid[]) WITH ORDINALITY ON CONFLICT (a) DO NOTHING",
        "INSERT INTO t (a, b) SELECT * FROM unnest($1::uuid[], $2::uuid[]) AS s(a, a) ON CONFLICT (a, b) DO NOTHING",
        "INSERT INTO t (a) SELECT * FROM unnest($1::uuid[]) AS s(a, b) ON CONFLICT (a) DO NOTHING",
        "INSERT INTO t (a) SELECT * FROM unnest($1::uuid[]) AS s(a uuid) ON CONFLICT (a) DO NOTHING",
        "INSERT INTO t (a) SELECT * FROM unnest($1::uuid[][]) ON CONFLICT (a) DO NOTHING",
        "INSERT INTO t (a) SELECT * FROM unnest($1) ON CONFLICT (a) DO NOTHING",
        "INSERT INTO t (a) SELECT * FROM unnest($1::part_record[]) ON CONFLICT (a) DO NOTHING",
        "INSERT INTO t (a) SELECT * FROM unnest(ARRAY[]) ON CONFLICT (a) DO NOTHING",
        "INSERT INTO t (a) SELECT * FROM unnest(ARRAY[ARRAY[1]]) ON CONFLICT (a) DO NOTHING",
        "INSERT INTO t (a) SELECT * FROM unnest(ARRAY[$1]) ON CONFLICT (a) DO NOTHING",
        "INSERT INTO t (a) SELECT * FROM pg_catalog.\"unnest\"($1::uuid[]) ON CONFLICT (a) DO NOTHING",
        "INSERT INTO t (a) SELECT * FROM public.unnest($1::uuid[]) ON CONFLICT (a) DO NOTHING",
        "INSERT INTO t (a) SELECT * FROM generate_series(1, 2) ON CONFLICT (a) DO NOTHING",
        "INSERT INTO t (a) SELECT * FROM pg_catalog.unnest($1::uuid[], $2::uuid[]) ON CONFLICT (a) DO NOTHING",
        "INSERT INTO t (a) (SELECT * FROM pending_items ORDER BY 1) ON CONFLICT (a) DO NOTHING",
        "INSERT INTO t (a) SELECT * FROM a UNION ALL SELECT a FROM b ON CONFLICT (a) DO NOTHING",
        "INSERT INTO t (a) SELECT a FROM a UNION ALL SELECT * FROM b ON CONFLICT (a) DO NOTHING",
    ] {
        let parsed = shape(sql);
        assert!(parsed.unexpanded_wildcard, "expected unexpanded wildcard: {sql}");
        assert_eq!(parsed.select_list, None, "{sql}");
        assert_eq!(parsed.projections, None, "{sql}");
    }
}

#[test]
fn verifies_scalar_array_cast_types() {
    for cast_type in [
        "uuid[]",
        "integer[]",
        "int[]",
        "int2[]",
        "int4[]",
        "int8[]",
        "bigint[]",
        "smallint[]",
        "text[]",
        "varchar[]",
        "boolean[]",
        "bool[]",
        "numeric[]",
        "decimal[]",
        "real[]",
        "double precision[]",
        "bytea[]",
        "date[]",
        "time[]",
        "timestamp[]",
        "timestamptz[]",
        "timetz[]",
        "interval[]",
        "json[]",
        "jsonb[]",
    ] {
        let sql = format!(
            "INSERT INTO t (a) SELECT * FROM unnest($1::{cast_type}) ORDER BY 1 ON CONFLICT (a) DO NOTHING"
        );
        let parsed = shape(&sql);
        assert!(
            !parsed.unexpanded_wildcard,
            "{cast_type} parsed as unexpanded wildcard"
        );
    }
}

#[test]
fn expand_select_list_classifies_direct_unnest_wildcard_and_values() {
    let body = |sql: &str| {
        let mut stmts = parse_postgres_sql(sql).unwrap();
        let Statement::Query(query) = stmts.remove(0) else {
            panic!("expected query: {sql}");
        };
        *query.body
    };

    assert!(matches!(
        expand_select_list(&body("SELECT * FROM unnest($1::uuid[])")),
        SelectExpansion::Mapped(cols) if cols == ["unnest.unnest"]
    ));
    assert!(matches!(
        expand_select_list(&body("SELECT * FROM pending_items")),
        SelectExpansion::UnexpandedWildcard
    ));
    assert!(matches!(
        expand_select_list(&body("VALUES (1)")),
        SelectExpansion::Other
    ));
}
