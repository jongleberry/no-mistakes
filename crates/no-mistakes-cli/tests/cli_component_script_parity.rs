// Test parity between Vue component scripts and identical TypeScript files.
use std::path::PathBuf;
use std::process::Command;

fn fixture_dir(sub: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/component-script-parity")
        .join(sub)
}

fn run_cli(args: &[&str], root: &PathBuf) -> serde_json::Value {
    let bin = env!("CARGO_BIN_EXE_no-mistakes");
    let output = Command::new(bin)
        .args(args)
        .arg("--root")
        .arg(root)
        .arg("--format")
        .arg("json")
        .output()
        .expect("run no-mistakes cli");
    serde_json::from_slice(&output.stdout).unwrap_or_else(|err| {
        panic!(
            "invalid json ({err}):\nstdout: {}\nstderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    })
}

fn normalize_rules(report: &serde_json::Value) -> Vec<(String, String, String)> {
    let mut rows: Vec<_> = report["rules"]
        .as_array()
        .expect("rules array")
        .iter()
        .map(|row| {
            let file = row["file"]
                .as_str()
                .unwrap_or("")
                .replace("Page.vue", "Page.EXT")
                .replace("Page.ts", "Page.EXT");
            (
                row["rule"].as_str().unwrap_or("").to_string(),
                file,
                row["target"].as_str().unwrap_or("").to_string(),
            )
        })
        .collect();
    rows.sort();
    rows
}

#[test]
fn vue_component_script_matches_typescript_for_rules_and_dead_exports() {
    let vue_root = fixture_dir("vue");
    let ts_root = fixture_dir("ts");

    let vue_check = run_cli(&["check"], &vue_root);
    let ts_check = run_cli(&["check"], &ts_root);
    let vue_rules = normalize_rules(&vue_check);
    let ts_rules = normalize_rules(&ts_check);
    assert_eq!(
        vue_rules, ts_rules,
        "vue check:\n{vue_check}\nts check:\n{ts_check}"
    );
    assert!(
        vue_rules
            .iter()
            .any(|(rule, _, _)| rule == "forbidden-calls"),
        "expected forbidden-calls finding: {vue_rules:?}"
    );
    assert!(
        vue_rules
            .iter()
            .any(|(rule, _, _)| rule == "entrypoint-effect-barrier"),
        "expected entrypoint-effect-barrier finding: {vue_rules:?}"
    );
    assert!(
        vue_rules
            .iter()
            .any(|(rule, _, target)| rule == "unconstructed-error-class" && target == "Child"),
        "expected unconstructed-error-class finding for Child: {vue_rules:?}"
    );

    let vue_dead = run_cli(&["dead-exports", "src/base.ts"], &vue_root);
    let ts_dead = run_cli(&["dead-exports", "src/base.ts"], &ts_root);
    assert_eq!(vue_dead, ts_dead);
}
