use super::*;
use no_mistakes_postgres_engine::{extract_embedded_sql_from_source, EmbeddedSqlFileFacts};
use std::path::Path;

fn extract(name: &str, options: &EmbeddedSqlOptions) -> EmbeddedSqlFileFacts {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/embedded")
        .join(name);
    extract_embedded_sql_from_source(&path, &std::fs::read_to_string(&path).unwrap(), options)
}

#[test]
fn undeclared_executors_distinguish_missing_and_unresolved_types() {
    let profile =
        EmbeddedSqlOptions::configured("@example/db", &["query".into(), "execute".into()])
            .with_scoped_executors(&[], &["Executor".into()]);
    let name = "undeclared-executor-types.ts";
    let facts = extract(name, &profile);
    let verdicts: Vec<_> = facts
        .undeclared_executor_types
        .iter()
        .map(|call| {
            evaluate(call).verdict("postgres-require-query-annotation", name, &profile, false)
        })
        .collect();
    let omitted = verdicts
        .iter()
        .filter(|v| v.subcheck == "undeclared-executor-type")
        .collect::<Vec<_>>();
    assert_eq!(omitted.len(), 8);
    assert!(omitted
        .iter()
        .all(|v| v.residual_reasons[0].contains("PoolClient")
            && v.residual_reasons[0].contains("executorTypeNames")));
    let unresolved = verdicts
        .iter()
        .filter(|v| v.subcheck != "undeclared-executor-type")
        .collect::<Vec<_>>();
    assert_eq!(unresolved.len(), 1);
    assert!(unresolved[0].residual_reasons[0]
        .contains("configured executor receiver of type `Executor`"));
}

#[test]
fn undeclared_executors_distinguish_value_names_from_receiver_types() {
    let name = "undeclared-known-import.ts";
    for configured in [false, true] {
        let types = if configured {
            vec!["connection".into()]
        } else {
            Vec::new()
        };
        let profile =
            EmbeddedSqlOptions::configured("@example/db", &[]).with_scoped_executors(&[], &types);
        let facts = extract(name, &profile);
        let call = &facts.undeclared_executor_types[0];
        let finding = evaluate(call).finding("postgres-no-offset", name);
        assert!(finding.message.contains("has no declared executor type"));
        assert_eq!(
            finding.message.contains("listing the value's name"),
            configured
        );
    }
}
