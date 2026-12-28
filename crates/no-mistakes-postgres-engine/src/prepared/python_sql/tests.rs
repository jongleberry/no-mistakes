use super::{driver, extract, select_calls, supports, Driver};
use crate::EmbeddedSqlOptions;
use std::path::Path;

#[test]
fn bytes_arguments_keep_executor_facts_when_literal_capture_is_disabled() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/check-baseline/advisory-initial/src/opaque.py"
    ));
    let (calls_with_literals, captured) = extract(source, true).unwrap();
    let (calls_without_literals, omitted) = extract(source, false).unwrap();
    assert!(captured.values().any(|value| value.starts_with("bytes:")));
    assert!(omitted.is_empty());
    assert_eq!(calls_with_literals.len(), 5);
    assert_eq!(
        calls_with_literals
            .iter()
            .map(|entry| entry.call.execution_range)
            .collect::<Vec<_>>(),
        calls_without_literals
            .iter()
            .map(|entry| entry.call.execution_range)
            .collect::<Vec<_>>(),
    );
}

#[test]
fn psycopg2_profiles_select_only_configured_driver_and_methods() {
    let py = Path::new("queries.py");
    let psycopg2_both = EmbeddedSqlOptions::configured(
        "psycopg2",
        &["execute".to_string(), "executemany".to_string()],
    );
    let psycopg2_exec = EmbeddedSqlOptions::configured("psycopg2", &["execute".to_string()]);
    let psycopg2_many = EmbeddedSqlOptions::configured("psycopg2", &["executemany".to_string()]);
    let psycopg2_other = EmbeddedSqlOptions::configured("psycopg2", &["query".to_string()]);
    let execute_options = EmbeddedSqlOptions::configured("psycopg", &["execute".to_string()]);

    assert_eq!(driver(&psycopg2_both), Some(Driver::Psycopg2));
    assert_eq!(driver(&psycopg2_exec), Some(Driver::Psycopg2));
    assert_eq!(driver(&psycopg2_many), Some(Driver::Psycopg2));
    assert_eq!(driver(&psycopg2_other), None);
    assert_eq!(driver(&execute_options), Some(Driver::Psycopg));
    assert!(supports(py, &psycopg2_both));
    assert!(!supports(py, &psycopg2_other));
    assert!(!supports(Path::new("queries.rs"), &psycopg2_both));

    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-offset/fixture/python-psycopg2/src/queries.py"
    ));
    let (calls, _) = extract(source, false).unwrap();
    assert_eq!(select_calls(&calls, &execute_options).len(), 0);
    assert_eq!(select_calls(&calls, &psycopg2_other).len(), 0);
    let exec_only = select_calls(&calls, &psycopg2_exec);
    let many_only = select_calls(&calls, &psycopg2_many);
    let both = select_calls(&calls, &psycopg2_both);
    assert!(exec_only.iter().all(|call| call.callee == "execute"));
    assert!(many_only.iter().all(|call| call.callee == "executemany"));
    assert_eq!(exec_only.len() + many_only.len(), both.len());
}

#[test]
fn translated_files_retain_original_lock_locations() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-offset/fixture/python-files/coordinates.sql"
    ));
    let mut prepared = no_mistakes_postgres_sql::parse::PreparedSql::new(source);
    assert!(prepared.retry_statements(super::file_parameters));
    assert_eq!(prepared.parse_policy().unwrap().len(), 4);
    let positions = prepared
        .tokens()
        .iter()
        .filter(|token| token.token.to_string() == "FOR")
        .map(|token| (token.span.start.line, token.span.start.column))
        .collect::<Vec<_>>();
    assert_eq!(positions, [(1, 35), (2, 44), (3, 33), (3, 82)]);
}

#[test]
fn unterminated_string_does_not_hide_an_earlier_parameterized_statement() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-offset/fixture/python-files/unterminated.sql"
    ));
    let prepared = no_mistakes_postgres_sql::parse::PreparedSql::new(source);
    assert!(prepared.tokens().is_empty());
    let recovered = prepared.recover_file(source, false, super::file_parameters);
    assert_eq!(recovered.len(), 2);
    assert!(recovered[0].complete);
    assert!(recovered[0].statement.to_string().contains("OFFSET 20"));
    assert!(recovered[1].recovery_failure.is_some());
}

#[test]
fn python_receiver_binding_paths() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-no-offset/fixture/python-binding-paths");
    for (file, expected) in [
        ("app/main.py", &[16][..]),
        ("app/guard.py", &[7, 13]),
        ("app/captures.py", &[]),
        ("controls/siblings.py", &[11, 12]),
        ("controls/package_alias.py", &[]),
        ("controls/rebound.py", &[]),
        ("controls/functions.py", &[6, 13, 27, 70]),
        ("controls/mutations.py", &[]),
        ("controls/loops.py", &[6, 8, 10, 25, 43, 50, 58]),
    ] {
        let source = std::fs::read_to_string(fixture.join(file)).unwrap();
        let (calls, _) = extract(&source, false).unwrap();
        let mut lines: Vec<_> = calls.iter().map(|entry| entry.call.line).collect();
        lines.sort_unstable();
        assert_eq!(lines, expected, "{file}");
    }
}

#[test]
fn grouping_parameters_keep_offset_coordinates() {
    use crate::prepared::sql::{project, SqlDemand};
    const DEMAND: SqlDemand = SqlDemand {
        postgres_body_bounds: false,
        postgres_bounds: false,
        postgres_catalog_usage: false,
        postgres_duplicate_keyed_lookups: false,
        postgres_grouping: false,
        postgres_resolved_queries: false,
        postgres_index_probes: false,
        postgres_json_writes: false,
        postgres_lock_inventory: false,
        postgres_query_complexity: false,
        postgres_sql_failure_lines: false,
        postgres_view_uses: false,
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-no-offset/fixture");
    for (file, expected) in [
        ("offset-alone/q/alone.sql", &[(1, 27)][..]),
        ("grouping-siblings/q/rollup.sql", &[(3, 27)]),
        ("grouping-parameters/q/cube.sql", &[(1, 83)]),
        ("grouping-parameters/q/combined.sql", &[(1, 64), (3, 11)]),
        ("grouping-parameters/q/fragment.sql", &[(1, 46), (2, 48)]),
    ] {
        let sql = std::fs::read_to_string(root.join(file)).unwrap();
        let (_, _, facts, _, _) = project::<()>(
            Path::new(file),
            Ok(sql.into()),
            &DEMAND,
            false,
            true,
            false,
            |_| None,
        );
        let facts = facts.unwrap().unwrap();
        let sites = facts[0]
            .offset_uses
            .iter()
            .map(|site| (site.line, site.column))
            .collect::<Vec<_>>();
        assert_eq!(sites, expected, "{file}");
    }
}

#[test]
fn grouping_parameters_map_inserted_comma_before_retrying_the_file() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-offset/fixture/grouping-parameters/q/combined.sql"
    ));
    let mut prepared = no_mistakes_postgres_sql::parse::PreparedSql::new(source);
    assert!(prepared.retry_statements(super::file_parameters));
    assert_eq!(prepared.parse_policy().unwrap().len(), 2);
    let comma = prepared
        .tokens()
        .iter()
        .find(|token| token.span.start.line == 2 && token.token.to_string() == ",")
        .unwrap();
    assert_eq!(comma.span.start.column, 35);
    assert_eq!(comma.span.start, comma.span.end);
}

#[test]
fn python_package_roots() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-no-offset/fixture/python-package-roots/app");
    let all = &[6, 12, 17, 23, 29, 35, 41, 49][..];
    for (case, expected) in [
        ("sibling", all),
        ("root", all),
        ("same", all),
        ("alias", all),
        ("direct", all),
        ("module", all),
        ("psycopg", all),
        ("psycopg2", all),
        ("local", &[5, 12, 18, 25, 32, 39]),
        ("other", &[]),
        ("foreign", &[]),
        ("collision", &[]),
        ("missing", &[]),
        ("shadows", &[]),
        ("sqlalchemy", &[]),
    ] {
        let source = std::fs::read_to_string(fixture.join(format!("{case}.py"))).unwrap();
        let (calls, _) = extract(&source, false).unwrap();
        let mut lines: Vec<_> = calls.iter().map(|entry| entry.call.line).collect();
        lines.sort_unstable();
        assert_eq!(lines, expected, "{case}");
    }
}
