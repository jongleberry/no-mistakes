use super::rules_path;
use serde_json::{json, Value};

// Group messages name the full selection. Compare sibling IDs and call
// evidence on grouped rows, and keep exact comparisons on ordinary rows.
fn sibling_finding(row: &Value) -> Option<Value> {
    const INVENTORY: &str = "postgres-lock-inventory";
    let Some(ids) = row["affectedRules"].as_array() else {
        return (row["rule"] != INVENTORY).then(|| row.clone());
    };
    let siblings = ids
        .iter()
        .filter(|id| **id != INVENTORY)
        .collect::<Vec<_>>();
    (!siblings.is_empty()).then(|| {
        json!([
            siblings,
            row["file"],
            row["line"],
            row["querySpan"],
            row["queryCause"]
        ])
    })
}

#[test]
fn co_demand_with_lock_reason_and_written_rows_only_preserves_sibling_rule_findings() {
    let root = rules_path("postgres-lock-inventory", "fixture", "executor-helper-args");
    let run = |config: &str| {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["--lock-timeout", "0", "check", "--root"])
            .arg(&root)
            .args(["--config", config, "--format", "json"])
            .output()
            .unwrap();
        assert_ne!(
            output.status.code(),
            Some(2),
            "{config}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        report["rules"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(sibling_finding)
            .collect::<Vec<_>>()
    };
    let without = run("without-inventory.yml");
    assert!(!without.is_empty());
    assert_eq!(without, run("co-demand-all-lock-rules.yml"));
}
