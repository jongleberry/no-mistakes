use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Output, Stdio};

fn parse_sql(input: Value) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["postgres", "parse-sql"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.to_string().as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn facts(input: Value) -> Value {
    let output = parse_sql(input);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn postgres_parse_sql_preserves_single_and_ordered_batch_facts() {
    let source = json!({
        "sql": include_str!("../../../fixtures/postgres-facts/source/like.sql"),
        "fileName": "like.sql"
    });
    let clean = json!({
        "sql": include_str!("../../../fixtures/postgres-facts/source/like-clean.sql")
    });
    let single = facts(source.clone());
    assert_eq!(single["fileName"], "like.sql");
    assert_eq!(single["diagnostics"], json!([]));
    assert_eq!(single["statements"][0]["kind"], "createTable");
    let batch = facts(json!([source, clean]));
    assert_eq!(batch, json!([single, facts(clean)]));
    assert_eq!(facts(json!([])), json!([]));
}

#[test]
fn postgres_parse_sql_rejects_missing_sql() {
    let output = parse_sql(json!({}));
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("expected a JSON object"));
}
