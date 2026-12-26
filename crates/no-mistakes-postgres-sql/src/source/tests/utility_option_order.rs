use super::super::{parse_postgres_source, PostgresSqlSource, PostgresSqlStatementKind as Kind};
use super::facts;

fn expect_function(kind: &Kind) -> &super::super::PostgresSqlFunction {
    let Kind::CreateFunction { function } = kind else {
        panic!("expected CreateFunction, got {kind:?}");
    };
    function
}

#[test]
fn saved_utility_option_orders_preserve_typed_facts() {
    let report = facts("utility-option-order-clean.sql");
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    assert_eq!(report.statements.len(), 32);

    let f0 = expect_function(&report.statements[0].facts);
    assert_eq!(f0.language.as_deref(), Some("sql"));
    assert_eq!(f0.behavior.as_deref(), Some("IMMUTABLE"));
    assert_eq!(f0.called_on_null.as_deref(), Some("STRICT"));
    assert_eq!(f0.parallel.as_deref(), Some("PARALLEL SAFE"));
    assert_eq!(f0.security.as_deref(), Some("SECURITY DEFINER"));
    assert_eq!(f0.configuration.len(), 2);
    assert_eq!(f0.body_sql.as_deref(), Some("AS 'SELECT 1'"));

    let f1 = expect_function(&report.statements[1].facts);
    assert!(f1.returns_set);
    assert_eq!(f1.language.as_deref(), Some("sql"));
    assert_eq!(f1.behavior.as_deref(), Some("STABLE"));
    assert_eq!(f1.called_on_null.as_deref(), Some("CALLED ON NULL INPUT"));
    assert_eq!(f1.parallel.as_deref(), Some("PARALLEL RESTRICTED"));
    assert_eq!(f1.security.as_deref(), Some("SECURITY INVOKER"));
    assert_eq!(f1.configuration.len(), 1);
    assert_eq!(f1.body_sql.as_deref(), Some("AS $$ SELECT 1 $$"));

    let f2 = expect_function(&report.statements[2].facts);
    assert_eq!(f2.language.as_deref(), Some("sql"));
    assert_eq!(f2.behavior.as_deref(), Some("VOLATILE"));
    assert_eq!(
        f2.called_on_null.as_deref(),
        Some("RETURNS NULL ON NULL INPUT")
    );
    assert_eq!(f2.parallel.as_deref(), Some("PARALLEL UNSAFE"));
    assert_eq!(f2.configuration.len(), 1);
    assert_eq!(f2.body_sql.as_deref(), Some("AS 'SELECT 1'"));

    let f3 = expect_function(&report.statements[3].facts);
    assert_eq!(f3.language.as_deref(), Some("c"));
    assert_eq!(f3.behavior.as_deref(), Some("IMMUTABLE"));
    assert_eq!(f3.called_on_null.as_deref(), Some("STRICT"));
    assert_eq!(f3.body_sql.as_deref(), Some("AS 'obj', 'sym'"));

    let f4 = expect_function(&report.statements[4].facts);
    assert_eq!(f4.behavior.as_deref(), Some("STABLE"));
    assert_eq!(f4.parallel.as_deref(), Some("PARALLEL SAFE"));
    assert_eq!(f4.body_sql.as_deref(), Some("RETURN 1"));

    let f5 = expect_function(&report.statements[5].facts);
    assert_eq!(f5.behavior.as_deref(), Some("VOLATILE"));
    assert_eq!(f5.called_on_null.as_deref(), Some("STRICT"));
    assert_eq!(f5.security.as_deref(), Some("SECURITY INVOKER"));

    let f6 = expect_function(&report.statements[6].facts);
    assert_eq!(f6.language.as_deref(), Some("plpython3u"));
    assert_eq!(f6.behavior.as_deref(), Some("IMMUTABLE"));
    assert_eq!(f6.parallel.as_deref(), Some("PARALLEL SAFE"));
    assert_eq!(f6.security.as_deref(), Some("SECURITY DEFINER"));

    let f7 = expect_function(&report.statements[7].facts);
    assert_eq!(f7.security.as_deref(), Some("SECURITY DEFINER"));
    assert_eq!(f7.behavior.as_deref(), Some("IMMUTABLE"));
    assert_eq!(f7.called_on_null.as_deref(), Some("STRICT"));

    for index in [8, 9] {
        let f = expect_function(&report.statements[index].facts);
        assert!(f.wrapper.complete, "{index}: {:?}", f.wrapper.diagnostics);
        assert_eq!(f.wrapper.statements.len(), 1);
        assert_eq!(f.wrapper.statements[0].sql, "SELECT 1;");
    }

    let f10 = expect_function(&report.statements[10].facts);
    assert_eq!(f10.configuration.len(), 2);
    assert_eq!(f10.security.as_deref(), Some("SECURITY DEFINER"));
    assert_eq!(f10.body_sql.as_deref(), Some("AS 'SELECT 1'"));

    let f11 = expect_function(&report.statements[11].facts);
    assert!(f11.returns_set);
    assert_eq!(f11.parallel.as_deref(), Some("PARALLEL RESTRICTED"));

    let f12 = expect_function(&report.statements[12].facts);
    assert_eq!(f12.behavior.as_deref(), Some("VOLATILE"));
    assert_eq!(
        f12.called_on_null.as_deref(),
        Some("RETURNS NULL ON NULL INPUT")
    );
    assert_eq!(f12.parallel.as_deref(), Some("PARALLEL UNSAFE"));

    let f13 = expect_function(&report.statements[13].facts);
    assert_eq!(f13.behavior.as_deref(), Some("IMMUTABLE"));
    assert_eq!(f13.body_sql.as_deref(), Some("AS 'obj', 'sym'"));

    let f14 = expect_function(&report.statements[14].facts);
    assert_eq!(f14.behavior.as_deref(), Some("IMMUTABLE"));
    assert_eq!(f14.body_sql.as_deref(), Some("RETURN 1"));

    let f15 = expect_function(&report.statements[15].facts);
    assert_eq!(f15.behavior.as_deref(), Some("STABLE"));

    let f16 = expect_function(&report.statements[16].facts);
    assert_eq!(f16.language.as_deref(), Some("plpython3u"));
    assert_eq!(f16.behavior.as_deref(), Some("IMMUTABLE"));

    let f17 = expect_function(&report.statements[17].facts);
    assert_eq!(f17.called_on_null.as_deref(), Some("STRICT"));
    assert_eq!(f17.security.as_deref(), Some("SECURITY INVOKER"));

    let f18 = expect_function(&report.statements[18].facts);
    assert_eq!(f18.language.as_deref(), Some("sql"));
    assert_eq!(f18.body_sql.as_deref(), Some("RETURN 1"));

    for (index, security, configs) in [(19, "SECURITY DEFINER", 1), (20, "SECURITY INVOKER", 2)] {
        let Kind::CreateProcedure { procedure } = &report.statements[index].facts else {
            panic!("expected CreateProcedure at {index}");
        };
        assert_eq!(procedure.language.as_deref(), Some("sql"));
        assert_eq!(procedure.security.as_deref(), Some(security));
        assert_eq!(procedure.configuration.len(), configs);
        assert!(
            procedure.wrapper.complete,
            "{index}: {:?}",
            procedure.wrapper.diagnostics
        );
    }

    for (index, statement) in report.statements.iter().enumerate().skip(21) {
        assert!(
            matches!(statement.facts, Kind::Other),
            "expected Other at {index}, got {:?}",
            statement.facts
        );
    }
}

#[test]
fn invalid_utility_option_orders_diagnose_and_recover() {
    let report = facts("utility-option-order-invalid.sql");
    assert_eq!(report.diagnostics.len(), 15, "{:?}", report.diagnostics);
    assert_eq!(report.statements.len(), 2, "{:?}", report.statements);
    assert!(matches!(report.statements[0].facts, Kind::Select { .. }));
    assert!(matches!(report.statements[1].facts, Kind::Select { .. }));
    assert_eq!(report.statements[0].sql, "SELECT 1;");
    assert_eq!(report.statements[1].sql, "SELECT 2;");
}

#[test]
fn every_extended_attribute_pairs_with_every_standard_option_in_both_orders() {
    let extended = [
        ("COST 1", false),
        ("ROWS 10", true),
        ("SUPPORT s.f", false),
        ("WINDOW", false),
        ("LEAKPROOF", false),
        ("NOT LEAKPROOF", false),
        ("TRANSFORM FOR TYPE int", false),
        ("EXTERNAL SECURITY DEFINER", false),
    ];
    let standard = [
        ("IMMUTABLE", "behavior", "IMMUTABLE"),
        ("STABLE", "behavior", "STABLE"),
        ("VOLATILE", "behavior", "VOLATILE"),
        ("STRICT", "null", "STRICT"),
        ("CALLED ON NULL INPUT", "null", "CALLED ON NULL INPUT"),
        (
            "RETURNS NULL ON NULL INPUT",
            "null",
            "RETURNS NULL ON NULL INPUT",
        ),
        ("PARALLEL SAFE", "parallel", "PARALLEL SAFE"),
        ("PARALLEL RESTRICTED", "parallel", "PARALLEL RESTRICTED"),
        ("PARALLEL UNSAFE", "parallel", "PARALLEL UNSAFE"),
        ("SECURITY INVOKER", "security", "SECURITY INVOKER"),
        ("SET search_path = public", "config", "1"),
        ("LANGUAGE sql", "language", "sql"),
    ];
    for (ext, returns_set) in extended {
        let ret = if returns_set { "SETOF int" } else { "int" };
        for (std_opt, field, expected) in standard {
            if ext == "EXTERNAL SECURITY DEFINER" && field == "security" {
                continue;
            }
            let lang = if field == "language" {
                ""
            } else {
                "LANGUAGE sql "
            };
            for (first, second) in [(ext, std_opt), (std_opt, ext)] {
                let sql = format!(
                    "CREATE FUNCTION pair_fn() RETURNS {ret} {lang}{first} {second} AS 'SELECT 1';"
                );
                let report = parse_postgres_source(&PostgresSqlSource {
                    sql: sql.clone(),
                    file_name: None,
                });
                assert!(
                    report.diagnostics.is_empty(),
                    "{sql}: {:?}",
                    report.diagnostics
                );
                assert_eq!(report.statements.len(), 1, "{sql}");
                let f = expect_function(&report.statements[0].facts);
                assert_eq!(f.language.as_deref(), Some("sql"), "{sql}");
                assert_eq!(f.body_sql.as_deref(), Some("AS 'SELECT 1'"), "{sql}");
                match field {
                    "behavior" => assert_eq!(f.behavior.as_deref(), Some(expected), "{sql}"),
                    "null" => assert_eq!(f.called_on_null.as_deref(), Some(expected), "{sql}"),
                    "parallel" => assert_eq!(f.parallel.as_deref(), Some(expected), "{sql}"),
                    "security" => assert_eq!(f.security.as_deref(), Some(expected), "{sql}"),
                    "config" => assert_eq!(f.configuration.len(), 1, "{sql}"),
                    "language" => assert_eq!(f.language.as_deref(), Some(expected), "{sql}"),
                    _ => unreachable!(),
                }
            }
        }
    }
}
