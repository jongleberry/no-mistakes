use super::super::tests::{test_catalog, test_options};
use super::{
    executed_unresolved_star, is_placeholder_relation, resolved_relations, ExecutedStarContext,
};
use super::{FragmentContext, FragmentStar, SqlStarProjectionFact};

#[test]
fn placeholder_and_resolved_relations_cover_all_branches() {
    assert!(is_placeholder_relation("sql_dynamic_outer.column"));
    assert!(is_placeholder_relation("SQL_PLACEHOLDER_12"));
    assert!(is_placeholder_relation("sql_placeholder_1.events"));
    assert!(is_placeholder_relation(
        "public.events_sql_placeholder_1_archive"
    ));
    assert!(!is_placeholder_relation("sql_placeholder_"));
    assert!(!is_placeholder_relation("sql_placeholder_x"));
    assert!(!is_placeholder_relation(
        "public.events_sql_placeholder_archive"
    ));
    assert!(!is_placeholder_relation("wide"));

    let ctx = FragmentContext {
        ctes: vec!["recent".to_string(), "wide".to_string()],
        derived_aliases: vec!["q".to_string()],
        mutation_target: Some(("public.orders".to_string(), Some("o".to_string()))),
        from_relations: vec![
            ("public.items".to_string(), None),
            ("accounts".to_string(), Some("a".to_string())),
        ],
        ..Default::default()
    };

    let direct = FragmentStar {
        returning: false,
        physical_target: false,
        qualifier: None,
        relation: Some("wide".to_string()),
        within_function: None,
        line: 1,
        column: 1,
        kind: Default::default(),
    };
    assert_eq!(
        resolved_relations(&direct, &ctx),
        vec![("wide".to_string(), false)]
    );

    let ret_qualified = FragmentStar {
        returning: true,
        physical_target: false,
        qualifier: Some("items".to_string()),
        relation: None,
        within_function: None,
        line: 1,
        column: 1,
        kind: Default::default(),
    };
    assert_eq!(
        resolved_relations(&ret_qualified, &ctx),
        vec![("public.items".to_string(), false)]
    );

    let ret_target = FragmentStar {
        returning: true,
        physical_target: false,
        qualifier: Some("o".to_string()),
        relation: None,
        within_function: None,
        line: 1,
        column: 1,
        kind: Default::default(),
    };
    assert_eq!(
        resolved_relations(&ret_target, &ctx),
        vec![("public.orders".to_string(), true)]
    );

    let ret_bare = FragmentStar {
        returning: true,
        physical_target: false,
        qualifier: None,
        relation: None,
        within_function: None,
        line: 1,
        column: 1,
        kind: Default::default(),
    };
    assert_eq!(
        resolved_relations(&ret_bare, &ctx),
        vec![("public.orders".to_string(), true)]
    );

    let sel_qualified = FragmentStar {
        returning: false,
        physical_target: false,
        qualifier: Some("a".to_string()),
        relation: None,
        within_function: None,
        line: 1,
        column: 1,
        kind: Default::default(),
    };
    assert_eq!(
        resolved_relations(&sel_qualified, &ctx),
        vec![("accounts".to_string(), false)]
    );

    let sel_cte = FragmentStar {
        returning: false,
        physical_target: false,
        qualifier: Some("recent".to_string()),
        relation: None,
        within_function: None,
        line: 1,
        column: 1,
        kind: Default::default(),
    };
    assert_eq!(
        resolved_relations(&sel_cte, &ctx),
        vec![("recent".to_string(), false)]
    );

    let sel_derived = FragmentStar {
        returning: false,
        physical_target: false,
        qualifier: Some("q".to_string()),
        relation: None,
        within_function: None,
        line: 1,
        column: 1,
        kind: Default::default(),
    };
    assert_eq!(
        resolved_relations(&sel_derived, &ctx),
        vec![("q".to_string(), false)]
    );

    let sel_unknown = FragmentStar {
        returning: false,
        physical_target: false,
        qualifier: Some("missing".to_string()),
        relation: None,
        within_function: None,
        line: 1,
        column: 1,
        kind: Default::default(),
    };
    assert!(resolved_relations(&sel_unknown, &ctx).is_empty());

    let ret_cte = FragmentStar {
        returning: true,
        physical_target: false,
        qualifier: Some("recent".to_string()),
        relation: None,
        within_function: None,
        line: 1,
        column: 1,
        kind: Default::default(),
    };
    assert_eq!(
        resolved_relations(&ret_cte, &ctx),
        vec![("recent".to_string(), false)]
    );

    let ret_missing = FragmentStar {
        returning: true,
        physical_target: false,
        qualifier: Some("missing".to_string()),
        relation: None,
        within_function: None,
        line: 1,
        column: 1,
        kind: Default::default(),
    };
    assert!(resolved_relations(&ret_missing, &ctx).is_empty());

    let ret_bare_none = FragmentStar {
        returning: true,
        physical_target: false,
        qualifier: None,
        relation: None,
        within_function: None,
        line: 1,
        column: 1,
        kind: Default::default(),
    };
    assert!(resolved_relations(&ret_bare_none, &FragmentContext::default()).is_empty());

    let sel_bare = FragmentStar {
        returning: false,
        physical_target: false,
        qualifier: None,
        relation: None,
        within_function: None,
        line: 1,
        column: 1,
        kind: Default::default(),
    };
    assert_eq!(
        resolved_relations(&sel_bare, &ctx),
        vec![
            ("public.items".to_string(), false),
            ("accounts".to_string(), false),
        ]
    );

    let dotted_ctx = super::super::super::fragment_parse::parse_context(
        r#"UPDATE public."audit.log" SET id = 1"#,
    );
    let dotted_star = FragmentStar {
        returning: true,
        physical_target: false,
        qualifier: Some(r#""audit.log""#.to_string()),
        relation: None,
        within_function: None,
        line: 1,
        column: 1,
        kind: Default::default(),
    };
    assert_eq!(
        resolved_relations(&dotted_star, &dotted_ctx),
        vec![(r#"public."audit.log""#.to_string(), true)]
    );

    let join_ctx = super::super::super::fragment_parse::parse_context(
        "UPDATE target SET id = 1 FROM (wide w JOIN narrow n ON w.id = n.id) AS j",
    );
    let join_ret = FragmentStar {
        returning: true,
        physical_target: false,
        qualifier: Some("j".to_string()),
        relation: None,
        within_function: None,
        line: 1,
        column: 1,
        kind: Default::default(),
    };
    assert_eq!(
        resolved_relations(&join_ret, &join_ctx),
        vec![("wide".to_string(), false), ("narrow".to_string(), false)]
    );
    let join_sel = FragmentStar {
        returning: false,
        physical_target: false,
        qualifier: Some("j".to_string()),
        relation: None,
        within_function: None,
        line: 1,
        column: 1,
        kind: Default::default(),
    };
    assert_eq!(
        resolved_relations(&join_sel, &join_ctx),
        vec![("wide".to_string(), false), ("narrow".to_string(), false)]
    );
}

#[test]
fn executed_unresolved_star_records_advisories_and_respects_exemptions() {
    let opts = test_options();
    let catalog = test_catalog();
    let source = Some("line1\nline2\nline3");

    let star = |relation: &str, within_function: Option<&str>, line: usize| SqlStarProjectionFact {
        relation: relation.to_string(),
        qualified: false,
        within_function: within_function.map(str::to_string),
        line,
        column: 1,
        target_kind: Default::default(),
    };

    assert!(executed_unresolved_star(
        &opts,
        &catalog,
        ExecutedStarContext {
            rel: "src/a.ts",
            source,
            returning: false,
            from_variant: true,
        },
        &star("sql_placeholder_1", Some("row_to_json"), 1),
    )
    .is_none());

    let returning = executed_unresolved_star(
        &opts,
        &catalog,
        ExecutedStarContext {
            rel: "src/a.ts",
            source,
            returning: true,
            from_variant: false,
        },
        &star("sql_placeholder_1", None, 2),
    )
    .unwrap();
    assert_eq!(returning.subcheck, "returning-star");
    assert_eq!(returning.span, (6, 11));

    let unknown = executed_unresolved_star(
        &opts,
        &catalog,
        ExecutedStarContext {
            rel: "src/a.ts",
            source,
            returning: false,
            from_variant: true,
        },
        &star("unknown_table", None, 99),
    )
    .unwrap();
    assert_eq!(unknown.subcheck, "select-star");
    assert!(unknown.residual_reasons[0].contains("unknown_table"));

    assert!(executed_unresolved_star(
        &opts,
        &catalog,
        ExecutedStarContext {
            rel: "src/a.ts",
            source,
            returning: true,
            from_variant: true,
        },
        &star("allowed_view", None, 1),
    )
    .is_none());
    assert!(executed_unresolved_star(
        &opts,
        &catalog,
        ExecutedStarContext {
            rel: "src/a.ts",
            source,
            returning: false,
            from_variant: true,
        },
        &star("narrow", None, 1),
    )
    .is_none());

    let placeholder = executed_unresolved_star(
        &opts,
        &catalog,
        ExecutedStarContext {
            rel: "src/a.ts",
            source,
            returning: false,
            from_variant: false,
        },
        &star("sql_placeholder_2", None, 1),
    )
    .unwrap();
    assert_eq!(placeholder.subcheck, "select-star");
    assert_eq!(placeholder.span, (0, 5));

    assert!(executed_unresolved_star(
        &opts,
        &catalog,
        ExecutedStarContext {
            rel: "src/a.ts",
            source,
            returning: false,
            from_variant: true,
        },
        &star("wide", None, 1),
    )
    .is_none());
}

#[test]
fn correlated_fragment_star_keeps_physical_target_with_same_named_cte() {
    use crate::explicit_columns::fragment_parse::{extract_fragment_stars, parse_context};
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-explicit-columns/fixture/fragment-review/fragments/physical-target.sql",
    );
    let sql = std::fs::read_to_string(path).unwrap();
    let stars = extract_fragment_stars(&sql, None);
    assert_eq!(stars.len(), 1, "{stars:?}");
    assert!(!stars[0].returning);
    let ctx = parse_context(&sql);
    assert_eq!(
        resolved_relations(&stars[0], &ctx),
        [("entries".to_owned(), true)]
    );
}
