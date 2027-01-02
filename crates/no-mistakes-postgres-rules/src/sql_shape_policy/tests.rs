use super::*;

#[test]
fn new_shapes_are_off_by_default() {
    let shapes = banned_shapes(&[]).unwrap();
    assert!(shapes.correlated_exists_set_operation);
    assert!(!shapes.not_in_subquery);
    assert!(!shapes.count_for_existence);
}

#[test]
fn unknown_shape_is_still_a_config_error() {
    let Err(error) = banned_shapes(&["not-in-subquery".into(), "sideways".into()]) else {
        panic!("compiled");
    };
    assert!(
        error
            .to_string()
            .contains("unknown bannedShapes value `sideways`"),
        "{error}"
    );
    assert!(
        banned_shapes(&["not-in-subquery".into(), "count-for-existence".into()])
            .unwrap()
            .not_in_subquery
    );
}

#[test]
fn prepared_calls_preserve_quoted_case_and_report_lines() {
    let sql = include_str!(
        "../../../../test-cases/rules/postgres-sql-shape-policy/fixture/banned-functions/names.sql"
    );
    let facts = no_mistakes_postgres_engine::extract_sql_statement_facts(sql);
    let options: serde_yaml::Value = serde_yaml::from_str(include_str!(
        "../../../../test-cases/rules/postgres-sql-shape-policy/configs/banned_name_pg_sleep.yml"
    ))
    .unwrap();
    let options = &options["rules"][0]["options"];
    let shapes = banned_shapes(
        &serde_yaml::from_value::<Vec<String>>(options["bannedShapes"].clone()).unwrap(),
    )
    .unwrap();
    let config: iteration::ShapeOptions =
        serde_yaml::from_value(options["shapeOptions"].clone()).unwrap();
    let names =
        functions::compile(&config.banned_function_call, shapes.banned_function_call).unwrap();
    let evaluator = Evaluator {
        default_search_path: &[],
        shapes: &shapes,
        iteration: &iteration::compile(&config).unwrap(),
        usage: None,
        banned_functions: &names,
    };
    assert_eq!(
        verdicts::judge(BANNED_FUNCTION_CALL, &facts, &evaluator, None).status,
        no_mistakes_postgres_engine::SqlVerdictStatus::Violation
    );
    let hits = functions::located_findings("names.sql", &facts, &shapes, &names, |line| line);
    assert_eq!(
        hits.iter().map(|(_, hit)| hit.line).collect::<Vec<_>>(),
        [1, 2, 3]
    );
}

#[test]
fn branch_verdicts_distinguish_the_enabled_checks_on_one_statement() {
    use no_mistakes_postgres_engine::{extract_sql_statement_facts, SqlVerdictStatus};
    let facts = extract_sql_statement_facts(include_str!(
        "../../../../test-cases/rules/postgres-sql-shape-policy/fixture/fail-shapes/sql/not-in.sql"
    ));
    let shapes = banned_shapes(&[NOT_IN_SUBQUERY.into(), LITERAL_LIMIT.into()]).unwrap();
    let options = iteration::compile(&iteration::ShapeOptions::default()).unwrap();
    let evaluator = Evaluator {
        default_search_path: &[],
        shapes: &shapes,
        iteration: &options,
        usage: None,
        banned_functions: &[],
    };
    let checks = verdicts::enabled_shapes(&shapes);
    assert_eq!(checks, [NOT_IN_SUBQUERY, LITERAL_LIMIT]);
    let violation = verdicts::judge(NOT_IN_SUBQUERY, &facts, &evaluator, None);
    assert_eq!(violation.status, SqlVerdictStatus::Violation);
    assert!(violation.survives_unknown);
    let clear = verdicts::judge(LITERAL_LIMIT, &facts, &evaluator, None);
    assert_eq!(clear.status, SqlVerdictStatus::ProvenClear);
}

#[test]
fn compile_options_default_to_exists_set_op() {
    let compiled = compile_options::<()>(&Options::default()).unwrap();
    assert!(compiled.fail_unanalyzable);
}

#[test]
fn rejects_unknown_options() {
    let error = compile_options::<()>(&Options {
        unanalyzable_sql: "fial".into(),
        ..Default::default()
    })
    .err()
    .expect("mode");
    assert!(error.to_string().contains("unanalyzableSql"), "{error}");
    let error = compile_options::<()>(&Options {
        banned_shapes: vec!["other-shape".into()],
        ..Default::default()
    })
    .err()
    .expect("shape");
    assert!(error.to_string().contains("bannedShapes"), "{error}");
    assert!(
        !compile_options::<()>(&Options {
            banned_shapes: vec!["correlated-exists-set-operation".into()],
            unanalyzable_sql: "ignore".into(),
            ..Default::default()
        })
        .unwrap()
        .fail_unanalyzable
    );
}

#[test]
fn catalog_selector_demand_preserves_diagnostic_shape_identity() {
    for (shape, requires_catalog) in [
        (CONSTANT_MATERIALIZED_CTE, false),
        (COUNT_BOOLEAN_EXPRESSION, false),
        (NOOP_UPSERT, false),
        (SELF_ASSIGNMENT_UPDATE, false),
        (DISJOINT_TARGET_OR, true),
        (VACUOUS_NOT_NULL_OR, true),
        (UPSERT_OVERWRITES_ALL, true),
        (UPDATED_AT_SWEEP, true),
    ] {
        let shapes = banned_shapes(&[shape.to_owned()]).unwrap();
        assert_eq!(shapes.unanalyzable_target(), shape);
        assert_eq!(
            shapes.requires_schema_catalog(),
            requires_catalog,
            "{shape}"
        );
    }
}

#[test]
fn option_overrides() {
    let compiled = compile_options::<()>(&Options {
        sql_include: vec!["migrations/**/*.sql".into()],
        import_specifier: "@other/db".into(),
        executor_names: vec!["run".into()],
        unanalyzable_sql: "ignore".into(),
        ..Default::default()
    })
    .unwrap();
    assert!(!compiled.fail_unanalyzable);
    assert_eq!(compiled.schema.sql_include, ["migrations/**/*.sql"]);
    assert_eq!(compiled.embedded.import_specifier, "@other/db");
    assert_eq!(compiled.embedded.executor_names, ["run"]);
}

#[test]
fn unanalyzable_sql_names_an_enabled_iteration_shape() {
    let shapes = |literal, sweep| BannedShapes {
        literal_limit: literal,
        keyset_only_sweep: sweep,
        ..Default::default()
    };
    assert_eq!(shapes(true, true).unanalyzable_target(), "literal-limit");
    assert_eq!(
        shapes(false, true).unanalyzable_target(),
        "keyset-only-sweep"
    );
}

#[test]
fn unanalyzable_sql_names_the_lookup_shape_when_it_is_the_only_one() {
    let shapes = BannedShapes {
        lookup_insert_before_read: true,
        ..Default::default()
    };
    assert_eq!(shapes.unanalyzable_target(), "lookup-insert-before-read");
}

#[test]
fn lookup_tables_are_validated() {
    let error = |yaml: &str| {
        compile_options::<()>(&serde_yaml::from_str::<Options>(yaml).unwrap())
            .err()
            .unwrap()
            .to_string()
    };
    let missing = error("bannedShapes: [lookup-insert-before-read]");
    assert!(missing.contains("requires lookupTables"), "{missing}");
    let invalid = error("bannedShapes: [lookup-insert-before-read]\nlookupTables: ['']");
    assert!(invalid.contains("invalid lookupTables entry"), "{invalid}");
}

#[test]
fn shape_options_are_validated() {
    let error = |yaml: &str| {
        compile_options::<()>(&serde_yaml::from_str::<Options>(yaml).unwrap())
            .err()
            .unwrap()
            .to_string()
    };
    let negative = error("shapeOptions: {literalLimit: {allowedValues: [1, -2]}}");
    assert!(
        negative.contains("allowedValues: negative value -2"),
        "{negative}"
    );
    let predicate = error("shapeOptions: {keysetOnlySweep: {nonSelectivePredicates: [' ']}}");
    assert!(
        predicate.contains("nonSelectivePredicates: empty string"),
        "{predicate}"
    );
    let table = error("shapeOptions: {keysetOnlySweep: {ignoreTables: ['']}}");
    assert!(table.contains("ignoreTables: empty string"), "{table}");
    assert!(compile_options::<()>(&Options::default()).is_ok());
    // An unparseable predicate is still compared textually.
    assert!(compile_options::<()>(
        &serde_yaml::from_str::<Options>(
            "shapeOptions: {keysetOnlySweep: {nonSelectivePredicates: ['(((']}}"
        )
        .unwrap()
    )
    .is_ok());
}

#[test]
fn every_scoped_configuration_error_is_rejected() {
    for entries in [
        "[{}]",
        "[{name: ' '}]",
        "[{name: uuidv7, clauses: []}]",
        "[{name: uuidv7, clauses: [WHERE]}]",
        "[{name: uuidv7, clauses: [where, where]}]",
        "[{name: uuidv7, hint: ' '}]",
        "[uuidv7, {name: UUIDV7}]",
        "[{name: uuidv7}, {name: uuidv7}]",
    ] {
        let options: Options = serde_yaml::from_str(&format!("executorNames: []\nbannedShapes: [banned-function-call]\nshapeOptions:\n  bannedFunctionCall:\n    functions: {entries}")).unwrap();
        let error = compile_options::<()>(&options)
            .err()
            .expect(entries)
            .to_string();
        assert!(
            error.starts_with(
                "postgres-sql-shape-policy option shapeOptions.bannedFunctionCall.functions"
            ),
            "{error}"
        );
    }
}

#[test]
fn untrusted_tag_reports_the_executor_line_only_in_fail_mode() {
    let name = "imported-sql-untrusted-default.ts";
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/embedded")
        .join(name);
    let mut options = Options {
        import_specifier: "@example/db".into(),
        executor_names: vec!["query".into()],
        ..Options::default()
    };
    let policy = compile_options::<()>(&options).unwrap();
    let facts = no_mistakes_postgres_engine::extract_embedded_sql_from_source(
        &path,
        &std::fs::read_to_string(&path).unwrap(),
        &policy.embedded,
    );
    let mut findings = Vec::new();
    unknown::record(name, |_, finding| findings.push(finding), &facts, &policy);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].line, 5);
    assert_eq!(findings[0].rule, RULE_ID);

    options.unanalyzable_sql = "ignore".into();
    let ignored = compile_options::<()>(&options).unwrap();
    unknown::record(
        name,
        |_, _| panic!("ignored call was reported"),
        &facts,
        &ignored,
    );
}
