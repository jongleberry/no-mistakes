use super::advisory::{
    check_executed_unresolved_star, is_placeholder_relation, resolved_relations,
    ExecutedStarContext,
};
use super::super::fragment_ast::FragmentStar;
use super::super::fragment_parse::FragmentContext;
use super::super::super::{compile_options, Options};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres::statements::SqlStarProjectionFact;
use crate::codebase::postgres::SchemaCatalog;

fn test_options() -> super::super::super::CompiledOptions {
    compile_options(&Options {
        import_specifier: "@example/db".to_string(),
        schema_catalog_path: "db/schema.json".to_string(),
        max_columns: Some(2),
        relations: vec!["wide".to_string()],
        ..Default::default()
    })
    .unwrap()
}

fn test_catalog() -> SchemaCatalog {
    SchemaCatalog::from_json(
        r#"{
            "formatVersion": 2,
            "coverage": "complete",
            "tables": {
                "wide": { "columns": { "id": { "dataType": "uuid" } } },
                "narrow": { "columns": { "id": { "dataType": "uuid" } } }
            },
            "views": {
                "allowed_view": { "columns": { "id": { "dataType": "uuid" } } }
            }
        }"#,
    )
    .unwrap()
}

#[test]
fn placeholder_and_resolved_relations_cover_all_branches() {
    assert!(is_placeholder_relation("sql_dynamic_outer.column"));
    assert!(is_placeholder_relation("SQL_PLACEHOLDER_12"));
    assert!(!is_placeholder_relation("sql_placeholder_"));
    assert!(!is_placeholder_relation("sql_placeholder_x"));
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
    };
    assert_eq!(resolved_relations(&direct, &ctx), vec![("wide".to_string(), false)]);

    let ret_qualified = FragmentStar {
        returning: true,
        physical_target: false,
        qualifier: Some("items".to_string()),
        relation: None,
        within_function: None,
        line: 1,
        column: 1,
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
    };
    assert_eq!(
        resolved_relations(&sel_bare, &ctx),
        vec![
            ("public.items".to_string(), false),
            ("accounts".to_string(), false),
        ]
    );

    let dotted_ctx = super::super::fragment_parse::parse_context(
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
    };
    assert_eq!(
        resolved_relations(&dotted_star, &dotted_ctx),
        vec![(r#"public."audit.log""#.to_string(), true)]
    );

    let join_ctx = super::super::fragment_parse::parse_context(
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
    let facts = CheckFactMap::default();
    let source = Some("line1\nline2\nline3");

    let star = |relation: &str, within_function: Option<&str>, line: usize| SqlStarProjectionFact {
        relation: relation.to_string(),
        qualified: false,
        within_function: within_function.map(str::to_string),
        line,
        column: 1,
    };

    check_executed_unresolved_star(
        &facts,
        &opts,
        &catalog,
        ExecutedStarContext {
            rel: "src/a.ts",
            source,
            returning: false,
            from_variant: true,
        },
        &star("sql_placeholder_1", Some("row_to_json"), 1),
    );
    assert!(facts.sql_verdicts().is_empty());

    check_executed_unresolved_star(
        &facts,
        &opts,
        &catalog,
        ExecutedStarContext {
            rel: "src/a.ts",
            source,
            returning: true,
            from_variant: false,
        },
        &star("sql_placeholder_1", None, 2),
    );
    check_executed_unresolved_star(
        &facts,
        &opts,
        &catalog,
        ExecutedStarContext {
            rel: "src/a.ts",
            source,
            returning: false,
            from_variant: true,
        },
        &star("unknown_table", None, 99),
    );
    check_executed_unresolved_star(
        &facts,
        &opts,
        &catalog,
        ExecutedStarContext {
            rel: "src/a.ts",
            source,
            returning: true,
            from_variant: true,
        },
        &star("allowed_view", None, 1),
    );
    check_executed_unresolved_star(
        &facts,
        &opts,
        &catalog,
        ExecutedStarContext {
            rel: "src/a.ts",
            source,
            returning: false,
            from_variant: true,
        },
        &star("narrow", None, 1),
    );
    check_executed_unresolved_star(
        &facts,
        &opts,
        &catalog,
        ExecutedStarContext {
            rel: "src/a.ts",
            source,
            returning: false,
            from_variant: false,
        },
        &star("sql_placeholder_2", None, 1),
    );
    check_executed_unresolved_star(
        &facts,
        &opts,
        &catalog,
        ExecutedStarContext {
            rel: "src/a.ts",
            source,
            returning: false,
            from_variant: true,
        },
        &star("wide", None, 1),
    );

    let verdicts = facts.sql_verdicts();
    assert_eq!(verdicts.len(), 3);
    assert_eq!(verdicts[0].subcheck, "select-star");
    assert_eq!(verdicts[0].span, (0, 5));
    assert_eq!(verdicts[1].subcheck, "returning-star");
    assert_eq!(verdicts[1].span, (6, 11));
    assert_eq!(verdicts[2].subcheck, "select-star");
    assert!(verdicts[2].residual_reasons[0].contains("unknown_table"));
}

#[path = "scanner_tests.rs"]
mod scanner_tests;
