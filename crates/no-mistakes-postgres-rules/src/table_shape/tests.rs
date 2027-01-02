use super::*;
use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_sql::usage::SqlCatalogUsage;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn fixture_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-table-shape/fixture")
        .join(name)
}

fn eval_fixture(
    dir: &Path,
    usage: Option<&SqlCatalogUsage>,
) -> Vec<no_mistakes_rule_kernel::finding::RuleFinding> {
    let yaml: serde_yaml::Value =
        serde_yaml::from_str(&std::fs::read_to_string(dir.join(".no-mistakes.yml")).unwrap())
            .unwrap();
    let mut options = yaml["rules"][0]["options"].clone();
    if !yaml["postgresCatalog"].is_null() {
        options["schemaCatalogPath"] = "schema.json".into();
    }
    let options: Options = serde_yaml::from_value(options).unwrap();
    let compiled = compile(&options, None).unwrap();
    let catalog =
        SchemaCatalog::from_json(&std::fs::read_to_string(dir.join("schema.json")).unwrap())
            .unwrap();
    evaluate(compiled, &catalog, usage).unwrap()
}

#[test]
fn option_errors_name_the_field() {
    let cases = [
        ("mode: source", "requires SQL patterns"),
        ("mode: source\nsqlInclude: [schema.sql]\nreportWriteOnlyColumns: true", "supports shapes and sqlInclude only"),
        ("mode: source\nsqlInclude: [schema.sql]\nshapes: [{allowedTypes: [text], forbiddenTypes: [uuid]}]", "choose either"),
        ("mode: source\nsqlInclude: [schema.sql]\nshapes: [{allowedTypes: []}]", "require matchColumnPattern"),
        ("mode: source\nsqlInclude: [schema.sql]\nshapes: [{requiredColumns: [{name: x, nullable: true}]}]", "supports only column names"),

        (
            "schemaCatalogPath: schema.json\nshapes: [{name: s, tablePattern: t, allowedTypes: [uuid]}]",
            "require source mode",
        ),
        (
            "mode: source\nsqlInclude: [schema.sql]\nshapes: [{name: s, tablePattern: t, matchPrimaryKeyColumn: token}]",
            "option matchPrimaryKeyColumn: provide a nonblank name",
        ),
        ("shapes: []\n", "option schemaCatalogPath: required"),
        ("schemaCatalogPath: ' '\n", "option schemaCatalogPath: required"),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: ' '\n    tablePattern: x\n",
            "option name: required",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: same\n    tablePattern: a\n  - name: same\n    tablePattern: b\n",
            "option name: duplicate entry same",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: ''\n",
            "option tablePattern: required",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: '('\n",
            "option tablePattern: invalid regex (:",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    requiredColumns:\n      - {}\n",
            "option requiredColumns: exactly one of name, names, or namePattern",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    requiredColumns:\n      - name: id\n        namePattern: x\n",
            "option requiredColumns: exactly one of name, names, or namePattern",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    requiredColumns:\n      - name: id\n        names: [a]\n",
            "option requiredColumns: exactly one of name, names, or namePattern",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    requiredColumns:\n      - names: []\n",
            "option requiredColumns.names: must not be empty",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    requiredColumns:\n      - names: [' ']\n",
            "option requiredColumns.names: blank column name",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    matchColumnPattern: ' '\n",
            "option matchColumnPattern: required",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    matchColumnPattern: '('\n",
            "option matchColumnPattern: invalid regex (:",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    requiredColumns:\n      - names: ['$1_currency_code']\n",
            "option requiredColumns.names: unknown capture $1",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    matchColumnPattern: '^(.+)_minor_units$'\n    requiredColumns:\n      - names: ['$2_currency_code']\n",
            "option requiredColumns.names: unknown capture $2",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    matchColumnPattern: '^(.+)_minor_units$'\n    requiredColumns:\n      - names: ['$0_currency_code']\n",
            "option requiredColumns.names: unknown capture $0",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    matchColumnPattern: '^(.+)_minor_units$'\n    requiredColumns:\n      - names: ['${missing}_currency_code']\n",
            "option requiredColumns.names: unknown capture ${missing}",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    matchColumnPattern: '^(.+)_minor_units$'\n    requiredColumns:\n      - names: ['${1']\n",
            "option requiredColumns.names: unclosed capture",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    matchColumnPattern: '^(.+)_minor_units$'\n    requiredColumns:\n      - names: ['${}']\n",
            "option requiredColumns.names: empty capture ${}",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    matchColumnPattern: '^(.+)_minor_units$'\n    requiredColumns:\n      - names: ['${bad-name}']\n",
            "option requiredColumns.names: invalid capture ${bad-name}",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    matchColumnPattern: '^(.+)_minor_units$'\n    requiredColumns:\n      - names: ['bad$']\n",
            "option requiredColumns.names: invalid capture reference",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    matchColumnPattern: '^(.+)_minor_units$'\n    requiredColumns:\n      - names: ['$missing_code']\n",
            "option requiredColumns.names: unknown capture $missing_code",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    matchPrimaryKeyDefaultFunction: ' '\n",
            "option matchPrimaryKeyDefaultFunction: required",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    matchPrimaryKeyDefaultFunction: 'uuidv7()'\n",
            "option matchPrimaryKeyDefaultFunction: invalid function name",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    matchPrimaryKeyDefaultFunction: 'a.b.c'\n",
            "option matchPrimaryKeyDefaultFunction: expected an unqualified or schema-qualified function name",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    requiredColumns:\n      - name: created_at\n        generatedFrom:\n          function: ' '\n          column: id\n",
            "option generatedFrom.function: required",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    requiredColumns:\n      - name: created_at\n        generatedFrom:\n          function: uuid_extract_timestamp\n          column: ' '\n",
            "option generatedFrom.column: required",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    requiredColumns:\n      - name: id\n        references: []\n",
            "option references: must not be empty",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    requiredColumns:\n      - name: id\n        references: [' ']\n",
            "option references: blank table",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    requiredColumns:\n      - name: ' '\n",
            "option requiredColumns: exactly one of name, names, or namePattern",
        ),
        (
            "schemaCatalogPath: schema.json\nbannedTablePatterns:\n  - pattern: ' '\n    message: because\n",
            "option pattern: required",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    requiredColumns:\n      - name: id\n        onDelete: whenever\n",
            "option onDelete: unknown value whenever",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    requiredColumns:\n      - name: id\n        foreignKey: false\n        onDelete: cascade\n",
            "option foreignKey: false conflicts with references or onDelete",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    primaryKeyTypes: ['']\n",
            "option primaryKeyTypes: empty string",
        ),
        (
            "schemaCatalogPath: schema.json\nbannedTablePatterns:\n  - pattern: '('\n    message: because\n",
            "option pattern: invalid regex (:",
        ),
        (
            "schemaCatalogPath: schema.json\nbannedTablePatterns:\n  - pattern: x\n    message: ' '\n",
            "option message: required",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    requiredTriggers:\n      - function: ' '\n",
            "option function: required",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    requiredTriggers:\n      - function: fn\n        timing: whenever\n",
            "option timing: unknown value whenever",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    requiredTriggers:\n      - function: fn\n        events: []\n",
            "option events: must not be empty",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    requiredTriggers:\n      - function: fn\n        events: [merge]\n",
            "option events: unknown event merge",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    requiredColumns:\n      - name: id\n        type: ' '\n",
            "option type: required",
        ),
        (
            "schemaCatalogPath: schema.json\nshapes:\n  - name: s\n    tablePattern: t\n    requiredTriggers:\n      - function: fn\n        events: [truncate]\n",
            "option forEachRow: truncate triggers are FOR EACH STATEMENT",
        ),
        (
            "schemaCatalogPath: schema.json\nreportUnreferencedObjects: true\n",
            "option sqlInclude: select production SQL files",
        ),
        (
            "schemaCatalogPath: schema.json\nallow:\n  - object: table:orders\n    reason: ' '\n",
            "option allow: entry table:orders needs a reason",
        ),
        (
            "schemaCatalogPath: schema.json\nallow:\n  - object: nope\n    reason: because\n",
            "option allow: invalid object ref nope",
        ),
        (
            "schemaCatalogPath: schema.json\nallow:\n  - object: table:orders\n    reason: one\n  - object: table:orders\n    reason: two\n",
            "option allow: duplicate entry table:orders",
        ),
    ];
    for (raw, expected) in cases {
        let options: Options = serde_yaml::from_str(raw).unwrap();
        let error = compile(&options, None).err().expect(expected);
        assert!(
            error.to_string().contains(expected),
            "{expected} not in {error}"
        );
    }
}

#[test]
fn has_name_matches_quote_ident_catalog_names() {
    let bare = BTreeSet::from(["my function".to_string()]);
    assert!(name::has_name(&bare, "\"my function\""));
    assert!(!name::has_name(&bare, "\"other function\""));
    let qualified = BTreeSet::from(["public.my function".to_string()]);
    assert!(name::has_name(&qualified, "public.\"my function\""));
}

#[test]
fn evaluate_saved_fixtures_preserves_shape_and_catalog_findings() {
    assert!(eval_fixture(&fixture_dir("pass"), None).is_empty());

    let fail_findings = eval_fixture(&fixture_dir("fail"), None);
    assert_eq!(fail_findings.len(), 1);
    assert_eq!(
        fail_findings[0].target.as_deref(),
        Some("table:order_history")
    );

    let stale = eval_fixture(&fixture_dir("fail-stale-allow"), None);
    assert!(stale[0]
        .message
        .contains("stale postgres-table-shape allow entry: table:missing"));

    let comment_targets: BTreeSet<_> = eval_fixture(&fixture_dir("comment-evidence"), None)
        .into_iter()
        .map(|finding| finding.target.unwrap())
        .collect();
    assert_eq!(
        comment_targets,
        BTreeSet::from(["table:pending_cursors".into(), "table:work_missing".into()])
    );

    let partition_targets: BTreeSet<_> = eval_fixture(&fixture_dir("default-only-range"), None)
        .into_iter()
        .map(|finding| finding.target.unwrap())
        .collect();
    assert_eq!(
        partition_targets,
        BTreeSet::from([
            "table:audit_events".into(),
            "table:legacy_events".into(),
            "table:nested_events".into()
        ])
    );

    let duplicate_findings = eval_fixture(&fixture_dir("duplicate-column-sets"), None);
    assert_eq!(duplicate_findings.len(), 1);
    assert_eq!(
        duplicate_findings[0].target.as_deref(),
        Some("table:backfill_cursors")
    );

    let discriminant_targets: BTreeSet<_> =
        eval_fixture(&fixture_dir("discriminant-triggers"), None)
            .into_iter()
            .map(|finding| finding.target.unwrap())
            .collect();
    assert_eq!(
        discriminant_targets,
        BTreeSet::from([
            "trigger:jobs.bare_reversed_guard".into(),
            "trigger:jobs.dollar_guard".into(),
            "trigger:jobs.escaped_guard".into(),
            "trigger:jobs.raise_alias_guard".into(),
            "trigger:jobs.typed_guard".into(),
        ])
    );

    let count_findings = eval_fixture(&fixture_dir("count-owners"), None);
    assert_eq!(count_findings.len(), 1);
    assert_eq!(
        count_findings[0].target.as_deref(),
        Some("column:projects.live_count")
    );
}

#[test]
fn evaluate_rejects_missing_usage_when_usage_reporting_is_active() {
    let dir = fixture_dir("pass");
    let catalog =
        SchemaCatalog::from_json(&std::fs::read_to_string(dir.join("schema.json")).unwrap())
            .unwrap();
    let options: Options = serde_yaml::from_str(
        "schemaCatalogPath: schema.json\nsqlInclude: [sql/**/*.sql]\nreportUnreferencedObjects: true\n",
    )
    .unwrap();
    let compiled = compile(&options, None).unwrap();
    let error = evaluate(compiled, &catalog, None).unwrap_err();
    assert!(
        error.to_string().contains(
            "postgres-table-shape SQL usage: missing; pass SqlCatalogUsage when usage reporting is enabled"
        ),
        "{error:#}"
    );
}

#[test]
fn evaluate_usage_reports_unreferenced_and_ambiguous_allow() {
    let dir = fixture_dir("ambiguous-column-allow");
    let sql = std::fs::read_to_string(dir.join("checks.sql")).unwrap();
    let statements = no_mistakes_postgres_sql::parse_postgres_sql(&sql).unwrap();
    let usage = SqlCatalogUsage::collect(&statements);
    let findings = eval_fixture(&dir, Some(&usage));
    assert!(
        findings.iter().any(|finding| finding
            .message
            .contains("stale postgres-table-shape allow entry: column:tenant.orders.id.")),
        "{findings:#?}"
    );
}

#[test]
fn expression_matchers_cover_ast_forms_and_reject_unparseable() {
    use expr::{
        expr_calls_function, expr_is_generated_from, parse_column_expression,
        parse_configured_function,
    };

    let uuidv7 = parse_configured_function("test", "uuidv7").unwrap();
    let qualified = parse_configured_function("test", "pg_catalog.uuidv7").unwrap();
    let current_ts = parse_configured_function("test", "current_timestamp").unwrap();
    let extract = parse_configured_function("test", "uuid_extract_timestamp").unwrap();

    for ok in [
        "uuidv7()",
        "((uuidv7())::uuid)",
        "CAST(pg_catalog.uuidv7() AS uuid)",
        "UUIDV7()",
    ] {
        let parsed = parse_column_expression(ok).unwrap();
        assert!(expr_calls_function(&parsed, &uuidv7), "{ok}");
    }
    assert!(expr_calls_function(
        &parse_column_expression("CURRENT_TIMESTAMP").unwrap(),
        &current_ts
    ));
    assert!(expr_calls_function(
        &parse_column_expression("pg_catalog.uuidv7()").unwrap(),
        &qualified
    ));
    for no in [
        "public.uuidv7()",
        "uuidv7()",
        "db.pg_catalog.uuidv7()",
        "uuidv7() OVER ()",
        "uuidv7() FILTER (WHERE true)",
        "uuidv7(DISTINCT 1)",
        "now()",
        "1 + 2",
        "CAST(uuidv7() AS text FORMAT 'YYYY')",
    ] {
        let parsed = parse_column_expression(no).unwrap();
        assert!(!expr_calls_function(&parsed, &qualified), "{no}");
    }

    for ok in [
        "uuid_extract_timestamp(id)",
        "(uuid_extract_timestamp((id)::uuid))::timestamptz",
        "CAST(pg_catalog.uuid_extract_timestamp(CAST(ID AS uuid)) AS timestamptz)",
        "uuid_extract_timestamp(\"id\")",
    ] {
        let parsed = parse_column_expression(ok).unwrap();
        assert!(expr_is_generated_from(&parsed, &extract, "id"), "{ok}");
    }
    for no in [
        "uuid_extract_timestamp(other_id)",
        "uuid_extract_timestamp(\"ID\")",
        "uuid_extract_timestamp()",
        "uuid_extract_timestamp(id, 'utc')",
        "uuid_extract_timestamp(*)",
        "uuid_extract_timestamp(x => id)",
        "uuid_extract_timestamp(DISTINCT id)",
        "uuid_extract_timestamp(id) OVER ()",
        "uuid_extract_timestamp(id) AT TIME ZONE 'UTC'",
        "uuid_extract_timestamp(id) + interval '1 second'",
        "other_fn(id)",
        "id",
    ] {
        let parsed = parse_column_expression(no).unwrap();
        assert!(!expr_is_generated_from(&parsed, &extract, "id"), "{no}");
    }

    for bad in [
        "",
        "   ",
        "uuidv7(+",
        "uuidv7() extra",
        "uuidv7(); SELECT 1",
    ] {
        assert!(parse_column_expression(bad).is_err(), "{bad}");
    }
}
