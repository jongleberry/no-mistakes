// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
//! `apps/[tenant]` is a project root. `apps/t` is what it would match as a character class.

use std::path::PathBuf;
use std::process::Command;

fn output(fixture: &str, args: &[&str], exit: i32) -> std::process::Output {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(fixture);
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .args(["--format", "json", "--lock-timeout", "0", "--root"])
        .arg(root)
        .output()
        .expect("no-mistakes binary should run");
    assert_eq!(
        output.status.code(),
        Some(exit),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn report(fixture: &str, args: &[&str], exit: i32) -> serde_json::Value {
    serde_json::from_slice(&output(fixture, args, exit).stdout).unwrap()
}

fn run(args: &[&str]) -> serde_json::Value {
    report("config/bracket-project-roots", args, 0)
}

fn texts<'a>(findings: &'a serde_json::Value, key: &str) -> Vec<&'a str> {
    findings
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding[key].as_str().unwrap())
        .collect()
}

#[test]
fn full_suite_triggers_stay_in_the_project() {
    for (folder, project) in [
        ("plain", Some("plain")),
        ("[tenant]", Some("tenant")),
        ("t", None),
    ] {
        let changed = format!("apps/{folder}/config/app.json");
        let plan = run(&[
            "tests",
            "plan",
            "vitest",
            "--full-suite-threshold=off",
            "--changed-file",
            &changed,
        ]);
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

#[test]
fn a_rule_that_repeats_the_project_root_checks_that_folder() {
    let check = report("postgres-project-scope/bracket-roots", &["check"], 1);
    assert_eq!(
        texts(&check["rules"], "file"),
        [
            "apps/[tenant]/sql/v1/second_page.sql",
            "apps/[tenant]/src/api/list.ts",
            "apps/plain/sql/v1/second_page.sql",
            "apps/plain/src/api/list.ts",
        ]
    );
}

#[test]
fn messages_name_the_folder_as_the_author_wrote_it() {
    let fixture = "config/bracket-project-missing-globs";
    let field = "testPlan.vitest.fullSuiteTriggers.projects.tenant[0]";
    assert_eq!(
        texts(&report(fixture, &["check"], 1)["rules"], "message"),
        [
            format!(".no-mistakes.yml: config path `apps/[tenant]/config/*.json` from `{field}` does not exist; correct the path, or remove the entry if the file is gone for good"),
            format!("{field}: missing path `apps/[tenant]/config/*.json`"),
        ]
    );
    let queues = report(fixture, &["queues", "check"], 1).to_string();
    assert!(
        queues.contains("queue glob 'apps/[tenant]/src/enqueue/*.ts' matches no files"),
        "{queues}"
    );
}

#[test]
fn a_catalog_warning_names_the_folder_as_the_author_wrote_it() {
    let check = report(
        "postgres-project-scope/bracket-roots",
        &["check", "--config", "no-migrations.yml"],
        1,
    );
    let unmatched = "PostgreSQL sqlInclude matched no migration files: ";
    let warnings = check["warnings"].as_array().unwrap();
    let texts: Vec<_> = warnings
        .iter()
        .filter_map(|warning| warning.as_str().unwrap().strip_prefix(unmatched))
        .collect();
    assert_eq!(
        texts,
        [
            r#"["apps/[tenant]/migrations/**"]; the supplement could not be compared with migration evidence"#,
            r#"["apps/[tenant]/migrations/v1/**"]"#,
        ]
    );
}

#[test]
fn a_glob_project_root_stops_the_command() {
    let plan = |config: &str, folder: &str, exit: i32| {
        let changed = format!("apps/{folder}/config/app.json");
        let args = [
            "tests",
            "plan",
            "vitest",
            "--full-suite-threshold=off",
            "--config",
            config,
        ];
        let output = output(
            "config/glob-project-roots",
            &[&args[..], &["--changed-file", &changed]].concat(),
            exit,
        );
        (changed, output)
    };
    for config in ["star.yml", "braces.yml", "question.yml", "class.yml"] {
        let (_, output) = plan(config, "a", 2);
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(
            error.contains("A project root is one folder, not a glob"),
            "{error}"
        );
    }
    for (config, folder) in [
        ("existing-brackets.yml", "[tenant]"),
        ("existing-braces.yml", "{legacy}"),
    ] {
        let (changed, output) = plan(config, folder, 0);
        let plan: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(
            plan["fallback_reason"],
            format!("apps project dependency changed: {changed}")
        );
    }
}
