// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
//! `apps/[tenant]` is a project root. `apps/t` is what it would match as a character class.

use std::path::PathBuf;
use std::process::Command;

fn run(args: &[&str]) -> serde_json::Value {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/config/bracket-project-roots");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .args(["--format", "json", "--lock-timeout", "0", "--root"])
        .arg(root)
        .output()
        .expect("no-mistakes binary should run");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn full_suite_triggers_stay_in_the_project() {
    for (folder, project) in [
        ("plain", Some("plain")),
        ("[tenant]", Some("tenant")),
        ("t", None),
    ] {
        let changed = format!("apps/{folder}/config/app.json");
        let plan = run(&["tests", "plan", "vitest", "--changed-file", &changed]);
        let expected = project.map(|name| format!("{name} project dependency changed: {changed}"));
        assert_eq!(
            plan["fallback_reason"].as_str(),
            expected.as_deref(),
            "{folder}"
        );
    }
}

#[test]
fn server_routes_stay_in_the_project() {
    let routes = run(&["server", "routes"]);
    let files: Vec<_> = routes
        .as_array()
        .unwrap()
        .iter()
        .map(|route| route["file"].as_str().unwrap())
        .collect();
    assert_eq!(
        files,
        [
            "apps/[tenant]/src/routes/users.ts",
            "apps/plain/src/routes/users.ts"
        ]
    );
}

#[test]
fn queue_and_sql_scopes_stay_in_the_project() {
    let files: Vec<_> = ["plain", "[tenant]", "t"]
        .iter()
        .flat_map(|folder| {
            ["sql/tables.sql", "src/enqueue/mail.ts"].map(|file| format!("apps/{folder}/{file}"))
        })
        .collect();
    let mut args = vec!["impacted-checks"];
    args.extend(files.iter().map(String::as_str));
    let report = run(&args);
    let skills: Vec<_> = report["skills"]
        .as_array()
        .unwrap()
        .iter()
        .map(|skill| (skill["name"].as_str().unwrap(), skill["files"].clone()))
        .collect();
    assert_eq!(
        skills,
        [
            (
                "postgresql-rules",
                serde_json::json!(["apps/[tenant]/sql/tables.sql", "apps/plain/sql/tables.sql"])
            ),
            (
                "queue-rules",
                serde_json::json!([
                    "apps/[tenant]/src/enqueue/mail.ts",
                    "apps/plain/src/enqueue/mail.ts"
                ])
            ),
        ]
    );
}

#[test]
fn the_configuration_check_finds_every_path() {
    assert_eq!(run(&["check"])["rules"], serde_json::json!([]));
}
