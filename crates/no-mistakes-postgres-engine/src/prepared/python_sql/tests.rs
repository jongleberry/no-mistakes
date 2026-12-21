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
