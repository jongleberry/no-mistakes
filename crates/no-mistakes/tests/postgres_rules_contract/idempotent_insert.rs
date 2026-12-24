use super::{run_filesystem_rules, Path};
use no_mistakes::codebase::postgres::SchemaCatalog;
use no_mistakes::codebase::rules::postgres_idempotent_insert::{
    evaluate_sql_batch, BatchPolicyOptions, SqlInput,
};

#[test]
fn prepared_idempotent_insert_preserves_replay_diagnostics() {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-idempotent-insert/fixture");
    let findings = run_filesystem_rules(&cases.join("fail-volatile"), None).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    let finding = &findings[0];
    assert_eq!(finding.rule, "postgres-idempotent-insert");
    assert_eq!(finding.target.as_deref(), Some("insert"));
    assert_eq!(finding.file, "sql/001.sql");
    assert_eq!(finding.line, 1);
    assert!(finding.message.contains("volatile value (now)"));
    let safe = run_filesystem_rules(&cases.join("pass-do-nothing"), None).unwrap();
    assert!(safe.is_empty(), "{safe:?}");
}

/// The batch API takes SQL strings and a catalog, without a repository.
#[test]
fn batch_api_judges_the_saved_replay_proof_fixtures() {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-idempotent-insert/fixture");
    for name in [
        "subscript-targets",
        "stable-subscripts",
        "not-exists-polarity",
        "atomic-declarations",
        "do-lock-table",
        "batch-comments",
    ] {
        let fixture = cases.join(name);
        let read = |path| std::fs::read_to_string(path).unwrap();
        let catalog = serde_json::from_str(&read(fixture.join("schema.json"))).unwrap();
        let catalog = SchemaCatalog::from_json_value("<catalog>", catalog).unwrap();
        let mut paths: Vec<_> = std::fs::read_dir(fixture.join("sql"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        paths.sort();
        let inputs: Vec<_> = paths
            .into_iter()
            .map(|path| SqlInput {
                file_name: format!("sql/{}", path.file_name().unwrap().to_str().unwrap()),
                sql: read(path),
            })
            .collect();
        let options = BatchPolicyOptions::default();
        let report = evaluate_sql_batch(&inputs, &catalog, &options).unwrap();
        let report = serde_json::to_value(report).unwrap();
        let lines: Vec<String> = ["findings", "advisories", "diagnostics"]
            .iter()
            .flat_map(|kind| {
                report[kind].as_array().unwrap().iter().map(move |item| {
                    let message = item["message"].as_str().unwrap();
                    format!("{kind} line {}: {message}", item["line"])
                })
            })
            .collect();
        insta::assert_snapshot!(
            format!("idempotent_insert_batch_{}", name.replace('-', "_")),
            lines.join("\n")
        );
    }
}
