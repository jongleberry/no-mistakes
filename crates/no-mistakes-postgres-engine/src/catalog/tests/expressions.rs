use super::super::expressions::{
    order_prefix_matches_for_qualifiers, order_prefix_matches_skipping_pinned,
};
use super::super::{
    normalize_expression, order_prefix_matches, parse_postgres_expression, CanonicalOrderKey,
};

fn key(expression: &str) -> CanonicalOrderKey {
    CanonicalOrderKey {
        expression: expression.to_owned(),
        ascending: true,
        nulls_first: false,
    }
}

#[test]
fn expression_comparison_requires_every_order_key_attribute() {
    assert!(order_prefix_matches(
        &[key("id"), key("created_at")],
        &[key("id")],
        false
    ));
    assert!(!order_prefix_matches(
        &[key("id")],
        &[key("id"), key("created_at")],
        false
    ));
    assert!(!order_prefix_matches(&[key("slug")], &[key("id")], false));

    let mut descending = key("id");
    descending.ascending = false;
    assert!(!order_prefix_matches(&[descending], &[key("id")], false));

    let mut nulls_first = key("id");
    nulls_first.nulls_first = true;
    assert!(!order_prefix_matches(&[nulls_first], &[key("id")], false));
    assert!(order_prefix_matches(&[key("input.id")], &[key("id")], true));
}

#[test]
fn postgres_expression_parser_handles_aliases_and_rejects_non_expressions() {
    assert_eq!(
        parse_postgres_expression("id AS alias").map(|expression| expression.to_string()),
        Some("id".to_owned())
    );
    assert!(parse_postgres_expression("*").is_none());
    assert!(parse_postgres_expression("id, name").is_none());
    assert!(parse_postgres_expression("lower(").is_none());
    assert!(!order_prefix_matches_for_qualifiers(
        &[key("lower(")],
        &[key("lower(id)")],
        &["items".to_owned()],
    ));
}

#[test]
fn normalization_preserves_quoted_strings_and_escaped_quotes() {
    assert_eq!(
        normalize_expression(" 'O''Brien'  ||  \"My Column\" "),
        "'O''Brien'||\"My Column\""
    );
}

#[test]
fn redundant_boolean_parentheses_normalize_but_precedence_is_kept() {
    // The catalog parenthesizes every conjunct; written predicates usually do not.
    assert_eq!(
        normalize_expression("((deleted_at IS NULL) AND (user_id IS NOT NULL))"),
        normalize_expression("deleted_at IS NULL AND user_id IS NOT NULL")
    );
    assert_eq!(
        normalize_expression("((a) AND ((b) AND (c)))"),
        normalize_expression("(a AND b) AND c")
    );
    assert_eq!(
        normalize_expression("(a AND b) OR c"),
        normalize_expression("a AND b OR c")
    );
    // Conjunct order stays significant; logical equivalence is not guessed.
    assert_ne!(
        normalize_expression("a IS NULL AND b IS NULL"),
        normalize_expression("b IS NULL AND a IS NULL")
    );
    // Parentheses that change precedence must survive.
    assert_ne!(
        normalize_expression("(a OR b) AND c"),
        normalize_expression("a OR b AND c")
    );
    assert_ne!(
        normalize_expression("a AND (b OR c)"),
        normalize_expression("a AND b OR c")
    );
    assert_ne!(
        normalize_expression("NOT (a AND b)"),
        normalize_expression("NOT a AND b")
    );
}

#[test]
fn pinned_leading_key_columns_drop_only_a_prefix() {
    let qualifiers = ["feed_items".to_owned()];
    let keys = [key("host_id"), key("guid")];
    let host = ["host_id".to_owned()];
    assert!(order_prefix_matches_skipping_pinned(
        &[key("guid")],
        &keys,
        &qualifiers,
        &host,
    ));
    assert!(order_prefix_matches_skipping_pinned(
        &[key("guid"), key("id")],
        &keys,
        &qualifiers,
        &host,
    ));
    assert!(order_prefix_matches_skipping_pinned(
        &[key("feed_items.guid")],
        &keys,
        &qualifiers,
        &host,
    ));
    assert!(!order_prefix_matches_skipping_pinned(
        &[key("guid")],
        &keys,
        &qualifiers,
        &[],
    ));
    assert!(!order_prefix_matches_skipping_pinned(
        &[key("slot")],
        &[key("host_id"), key("guid"), key("slot")],
        &qualifiers,
        &["guid".to_owned()],
    ));
    assert!(order_prefix_matches_skipping_pinned(
        &[key("other")],
        &keys,
        &qualifiers,
        &["host_id".to_owned(), "guid".to_owned()],
    ));
    assert!(order_prefix_matches_skipping_pinned(
        &[],
        &keys,
        &qualifiers,
        &["host_id".to_owned(), "guid".to_owned()],
    ));
    let mut descending = key("guid");
    descending.ascending = false;
    descending.nulls_first = true;
    assert!(!order_prefix_matches_skipping_pinned(
        &[descending],
        &keys,
        &qualifiers,
        &host,
    ));
    let mut nulls_first = key("guid");
    nulls_first.nulls_first = true;
    assert!(!order_prefix_matches_skipping_pinned(
        &[nulls_first],
        &keys,
        &qualifiers,
        &host,
    ));
    assert!(!order_prefix_matches_skipping_pinned(
        &[key("other.guid")],
        &keys,
        &qualifiers,
        &host,
    ));
    assert!(!order_prefix_matches_skipping_pinned(
        &[key("email")],
        &[key("lower(email)")],
        &qualifiers,
        &["email".to_owned()],
    ));
    assert!(order_prefix_matches_skipping_pinned(
        &[key("lower(email)")],
        &[key("host_id"), key("lower(email)")],
        &qualifiers,
        &host,
    ));
    assert!(order_prefix_matches_skipping_pinned(
        &[key("rest")],
        &[
            CanonicalOrderKey {
                expression: "\"Order Id\"".to_owned(),
                ascending: true,
                nulls_first: false,
            },
            key("rest"),
        ],
        &qualifiers,
        &["Order Id".to_owned()],
    ));
}

#[test]
fn normalize_expression_preserves_token_boundaries() {
    assert_ne!(
        normalize_expression("x IS NULL"),
        normalize_expression("xisnull")
    );
    assert_ne!(
        normalize_expression("NEW.a IS NULL"),
        normalize_expression("NEW.aisnull")
    );
    assert_ne!(normalize_expression("a - -1"), normalize_expression("a--1"));
    assert_ne!(normalize_expression("a / *b"), normalize_expression("a/*b"));
    assert_eq!(
        normalize_expression("x   IS   NULL"),
        normalize_expression("x IS NULL")
    );
    assert_eq!(
        normalize_expression("score>=-1"),
        normalize_expression("score >= -1")
    );
    assert_eq!(
        normalize_expression("score >=- 1"),
        normalize_expression("score >= -1")
    );
    assert_eq!(
        normalize_expression("foo(score>=-1"),
        normalize_expression("foo(score >= -1")
    );
    assert_ne!(
        normalize_expression("flags # -mask"),
        normalize_expression("flags #- mask")
    );
    assert_ne!(
        normalize_expression("(flags # -mask) > 0"),
        normalize_expression("(flags #- mask) > 0")
    );

    let snapshot = super::super::snapshot::Snapshot {
        tables: [(
            "items".to_owned(),
            super::super::snapshot::SnapshotTable {
                indexes: [(
                    "items_score_uidx".to_owned(),
                    super::super::snapshot::SnapshotIndex {
                        unique: true,
                        valid: true,
                        ready: true,
                        live: Some(true),
                        access_method: "btree".to_owned(),
                        keys: vec![super::super::snapshot::SnapshotIndexKey {
                            column: Some("id".to_owned()),
                            expression: "id".to_owned(),
                            ..Default::default()
                        }],
                        predicate: Some("score >= -1".to_owned()),
                        ..Default::default()
                    },
                )]
                .into_iter()
                .collect(),
                ..Default::default()
            },
        )]
        .into_iter()
        .collect(),
        ..Default::default()
    };
    let catalog = super::super::build::from_snapshot("test.json", snapshot).unwrap();
    assert!(matches!(
        catalog.resolve_columns("items", &["id".to_owned()], Some("score>=-1")),
        super::super::ResolvedArbiter::Exact(_)
    ));
    assert!(matches!(
        catalog.resolve_columns("items", &["id".to_owned()], Some("score >=- 1")),
        super::super::ResolvedArbiter::Exact(_)
    ));
}

fn normalize_test_predicate(expression: &str) -> String {
    super::super::expressions::normalize_predicate_expression(
        expression,
        &|name| {
            match name {
                "state" => Some("invoice_state"),
                "score" => Some("bigint"),
                "currency" => Some("character(3)"),
                "amount" => Some("numeric(10,2)"),
                "status" => Some("character varying(20)"),
                "event_time" => Some("timestamp(3) without time zone"),
                _ => None,
            }
            .map(|ty| (ty, false))
        },
        &Default::default(),
    )
}

#[test]
fn normalize_predicate_strips_literal_reprint_casts() {
    assert_eq!(
        normalize_test_predicate("(state <> ('paid')::invoice_state)"),
        normalize_test_predicate("state <> 'paid'"),
    );
    assert_eq!(
        normalize_test_predicate("'paid'::invoice_state <> state"),
        normalize_test_predicate("'paid' <> state"),
    );
}

#[test]
fn normalize_predicate_keeps_non_literal_casts() {
    assert_ne!(
        normalize_test_predicate("state::text <> 'paid'"),
        normalize_test_predicate("state <> 'paid'"),
    );
    assert_eq!(
        normalize_test_predicate("state::text <> 'paid'"),
        normalize_test_predicate("(state::text <> 'paid')"),
    );
}

#[test]
fn normalize_predicate_preserves_nested_literal_casts() {
    assert_ne!(
        normalize_test_predicate("score > '1'::numeric::bigint"),
        normalize_test_predicate("score > '1'"),
    );
}

#[test]
fn normalize_predicate_falls_back_on_unparsable_input() {
    assert_eq!(
        normalize_test_predicate("state <> 'paid' AND"),
        "state<>'paid'and",
    );
}

#[test]
fn normalize_predicate_keeps_explicit_temporal_precision() {
    assert_ne!(
        normalize_test_predicate("event_time >= '2026-01-01 00:00:00.001'::timestamp(1)"),
        normalize_test_predicate("event_time >= '2026-01-01 00:00:00.001'"),
    );
}

#[test]
fn normalize_predicate_strips_null_safe_comparison_reprints() {
    assert_eq!(
        normalize_test_predicate("(NOT (state IS DISTINCT FROM 'paid'::invoice_state))"),
        normalize_test_predicate("state IS NOT DISTINCT FROM 'paid'"),
    );
}

#[test]
fn normalize_predicate_preserves_narrowing_and_unrelated_casts() {
    assert_ne!(
        normalize_test_predicate("NOT active"),
        normalize_test_predicate("active")
    );
    assert_ne!(
        normalize_test_predicate("NOT (state IS NULL)"),
        normalize_test_predicate("state IS NULL")
    );
    for (cast, plain) in [
        ("currency = 'USD'::character", "currency = 'USD'"),
        ("amount > '1.25'::numeric(2,1)", "amount > '1.25'"),
        ("state::text = 'paid'::text", "state = 'paid'"),
        ("status::integer = '1'::integer", "status = '1'"),
        (
            "state IS DISTINCT FROM 'paid'",
            "state IS NOT DISTINCT FROM 'paid'",
        ),
    ] {
        assert_ne!(
            normalize_test_predicate(cast),
            normalize_test_predicate(plain),
            "{cast}"
        );
    }
}

#[test]
fn normalize_predicate_matches_catalog_comparison_types() {
    for (catalog, migration) in [
        ("((status)::text = 'paid'::text)", "status = 'paid'"),
        ("(currency = 'USD'::bpchar)", "currency = 'USD'"),
        ("(amount > '0'::numeric)", "amount > '0'"),
    ] {
        assert_eq!(
            normalize_test_predicate(catalog),
            normalize_test_predicate(migration),
            "{catalog}"
        );
    }
}
