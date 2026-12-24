use std::path::PathBuf;
use std::process::{Command, Output};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes"))
}

fn fixture(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(name)
            .join("fixture"),
    )
}

fn run(args: &[&str]) -> Output {
    Command::new(bin())
        .args(args)
        .output()
        .expect("no-mistakes should run")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout should be utf8")
}

fn json(output: &Output) -> serde_json::Value {
    serde_json::from_str(&stdout(output)).expect("stdout should be json")
}

#[test]
fn importers_reports_direct_importers_and_count() {
    let root = fixture("queries");
    let output = run(&[
        "importers",
        "util.ts",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert!(output.status.success());
    let value = json(&output);
    assert_eq!(value["dependentsCount"], 3);
    assert_eq!(
        value["directImporters"],
        serde_json::json!(["barrel.ts", "broken.ts", "consumer.ts"])
    );
}

#[test]
fn importers_tests_flag_adds_impacted_tests() {
    let root = fixture("queries");
    let output = run(&[
        "importers",
        "util.ts",
        "--root",
        root.to_str().unwrap(),
        "--tests",
        "--json",
    ]);
    assert!(output.status.success());
    assert_eq!(json(&output)["testImpact"]["count"], 1);
}

#[test]
fn exports_of_lists_exports_and_importers() {
    let root = fixture("queries");
    let output = run(&[
        "exports-of",
        "util.ts",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert!(output.status.success());
    assert_eq!(json(&output)["exports"][0]["name"], "used");
}

#[test]
fn exports_of_no_importers_omits_reverse_consumers() {
    let root = fixture("queries");
    let output = run(&[
        "exports-of",
        "util.ts",
        "--root",
        root.to_str().unwrap(),
        "--no-importers",
        "--json",
    ]);

    assert!(output.status.success());
    let exports = json(&output)["exports"].as_array().unwrap().clone();
    assert!(!exports.is_empty());
    assert!(exports
        .iter()
        .all(|export| export["importers"].as_array().unwrap().is_empty()));
}

#[test]
fn dead_exports_exits_non_zero_when_dead() {
    let root = fixture("queries");
    let output = run(&[
        "dead-exports",
        "util.ts",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(json(&output)["anyDead"], true);
}

#[test]
fn dead_exports_marks_a_removed_positional_name_dead() {
    let root = fixture("queries");
    let output = run(&[
        "dead-exports",
        "util.ts",
        "removed",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);

    assert_eq!(output.status.code(), Some(1));
    let value = json(&output);
    assert_eq!(value["anyDead"], true);
    assert_eq!(
        value["results"],
        serde_json::json!([{
            "name": "removed",
            "referenced": false,
            "importerCount": 0,
        }])
    );
}

#[test]
fn call_sites_reports_argument_shapes() {
    let root = fixture("queries");
    let output = run(&[
        "call-sites",
        "util.ts",
        "used",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert!(output.status.success());
    assert_eq!(json(&output)["callSites"].as_array().unwrap().len(), 4);
}

#[test]
fn resolve_check_exit_codes() {
    let root = fixture("queries");
    let broken = run(&[
        "resolve-check",
        "broken.ts",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(broken.status.code(), Some(1));
    assert_eq!(json(&broken)["allResolve"], false);

    let clean = run(&[
        "resolve-check",
        "consumer.ts",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert!(clean.status.success());
}

#[test]
fn resolve_check_batch_is_deterministic_and_reports_partial_failure() {
    let root = fixture("queries");
    let output = run(&[
        "resolve-check",
        "consumer.ts",
        "broken.ts",
        "consumer.ts",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(1));
    let value = json(&output);
    assert_eq!(value["allResolve"], false);
    assert_eq!(value["unresolvedFiles"], serde_json::json!(["broken.ts"]));
    assert_eq!(
        value["results"]
            .as_array()
            .unwrap()
            .iter()
            .map(|result| result["file"].as_str().unwrap())
            .collect::<Vec<_>>(),
        vec!["broken.ts", "consumer.ts"]
    );
}

#[test]
fn human_output_is_readable() {
    let root = fixture("queries");
    let output = run(&[
        "dead-exports",
        "util.ts",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "human",
    ]);
    assert!(stdout(&output).contains("dead: DEAD"));
}

#[test]
fn dependents_of_a_worker_include_producers_wherever_they_stand() {
    let root = fixture("queue-producer-forms");
    let output = run(&[
        "dependents",
        "worker.ts",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success());
    insta::assert_snapshot!(
        "dependents_queue_producer_forms",
        serde_json::to_string_pretty(&json(&output)).unwrap()
    );
}

#[test]
fn each_worker_reaches_the_processors_its_handler_uses() {
    let root = fixture("queue-worker-processors");
    // The jobs that lead straight to each processors module. The handler of
    // the pushes worker is imported, so it keeps both of its modules.
    for (module, job) in [
        ("email", "queues.ts#sendWelcome"),
        ("sms", "queues.ts#sendCode"),
        ("reports", "reports-queues.ts#build"),
        ("audits", "audits-queues.ts#build"),
        ("android", "pushes-queues.ts#deliverAndroid"),
        ("ios", "pushes-queues.ts#deliverIos"),
    ] {
        let processors = format!("{module}/processors.ts");
        let output = run(&[
            "dependents",
            &processors,
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
        ]);
        assert!(output.status.success());
        let report = json(&output);
        let jobs: Vec<_> = report["files"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|file| file["depth"] == 1 && file["job"].is_string())
            .map(|file| {
                let (queue, job) = (&file["queueFile"], &file["job"]);
                format!("{}#{}", queue.as_str().unwrap(), job.as_str().unwrap())
            })
            .collect();
        assert_eq!(jobs, [job], "{module}");
    }
}

#[test]
fn two_queues_of_one_file_share_a_job_of_the_same_name() {
    let root = fixture("queue-worker-processors").with_file_name("shared-job-name");
    let output = run(&[
        "dependencies",
        "cleanup.ts",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success());
    let report = json(&output);
    let files = report["files"].as_array().unwrap();
    let reached: Vec<_> = files.iter().filter_map(|f| f["path"].as_str()).collect();
    assert!(reached.contains(&"email/processors.ts"));
    assert!(reached.contains(&"sms/processors.ts"));
}

#[test]
fn a_test_that_passes_a_queue_to_a_helper_stays_in_the_plan() {
    let root = fixture("playwright-queue-hidden-receiver");
    let diff = root.join("rename.diff");
    let output = run(&[
        "test",
        "plan",
        "playwright",
        "--root",
        root.to_str().unwrap(),
        "--diff",
        diff.to_str().unwrap(),
        "--environment",
        "prePush",
        "--json",
    ]);
    assert!(output.status.success());
    let plan = json(&output);
    assert_eq!(plan["fallback_triggered"], false);
    let tests = plan["selected_tests"].as_array().unwrap();
    let selected: Vec<_> = tests.iter().map(|test| &test["test_file"]).collect();
    assert_eq!(selected, ["tests/e2e/welcome.spec.ts"]);
}
