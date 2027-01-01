use super::{extract_executed_postgres_sql_json_impl, json, Path, Value};

#[test]
fn append_contract_keeps_contributors_without_certifying_a_partial_statement() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/sql-outputs/append");
    let helper = json!({"module":"./helpers.mts","name":"h"});
    let sources: Vec<_> = ["demo.mts", "edges.mts"].map(|file| {
        json!({"fileName": file,"source": std::fs::read_to_string(root.join(file)).unwrap()})
    }).into();
    let report: Value = serde_json::from_str(
        &extract_executed_postgres_sql_json_impl(json!({
            "sources":sources, "importSpecifier":"db", "executorNames":["read"],
            "trustedSqlTags":[{"module":"sql-template-strings","name":"default"}],
            "sqlOutputs":{"helpers":[helper]}
        }))
        .unwrap(),
    )
    .unwrap();
    let rows = report["sqlOutputs"].as_array().unwrap();
    assert_eq!(rows.len(), 11);
    assert!(rows.iter().all(|row| row["complete"] == false));
    let from_helper = rows
        .iter()
        .filter(|row| row["helpers"] == json!([helper]))
        .collect::<Vec<_>>();
    assert_eq!(
        from_helper
            .iter()
            .filter(|row| row["kind"] == "executed")
            .count(),
        3
    );
    assert_eq!(
        from_helper
            .iter()
            .filter(|row| row["kind"] == "appended")
            .count(),
        4
    );
}
