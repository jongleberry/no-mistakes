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
fn dependents_of_a_page_include_a_navigation_inside_an_inline_handler() {
    let root = fixture("route-inline-handler");
    let output = run(&[
        "dependents",
        "app/destination/page.tsx",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success());
    insta::assert_snapshot!(
        "dependents_route_inline_handler",
        serde_json::to_string_pretty(&json(&output)).unwrap()
    );
}

#[test]
fn dependents_of_a_page_exclude_a_call_to_a_local_function_named_like_a_helper() {
    let root = fixture("route-shadowed-helper");
    let output = run(&[
        "dependents",
        "app/admin/page.tsx",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success());
    insta::assert_snapshot!(
        "dependents_route_shadowed_helper",
        serde_json::to_string_pretty(&json(&output)).unwrap()
    );
}

#[test]
fn forbidden_dependencies_follow_a_navigation_inside_an_inline_handler() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/forbidden-dependencies/inline-route"),
    );
    let output = run(&[
        "check",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(
        "forbidden_dependencies_inline_route",
        serde_json::to_string_pretty(&json(&output)).unwrap()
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

/// The processors modules that `producer` reaches in a folder beside the
/// `queue-worker-processors` fixture.
fn reached_processors(folder: &str, producer: &str) -> Vec<String> {
    processors_through(folder, producer, &[])
}

/// The same through queue edges only, not through the imports of a worker file.
fn queue_processors(folder: &str, producer: &str) -> Vec<String> {
    processors_through(folder, producer, &["--relationship", "queue"])
}

fn processors_through(folder: &str, producer: &str, options: &[&str]) -> Vec<String> {
    let root = fixture("queue-worker-processors").with_file_name(folder);
    let root = root.to_str().unwrap();
    let command = ["dependencies", producer, "--root", root, "--format", "json"];
    let output = run(&[&command, options].concat());
    assert!(output.status.success());
    let report = json(&output);
    let files = report["files"].as_array().unwrap();
    let paths = files.iter().filter_map(|file| file["path"].as_str());
    let modules = paths.filter_map(|path| path.strip_suffix("/processors.ts"));
    let mut modules: Vec<_> = modules.map(str::to_string).collect();
    modules.sort();
    modules
}

#[test]
fn a_producer_reaches_the_processors_of_its_own_queue() {
    assert_eq!(
        reached_processors("shared-job-name", "cleanup.ts"),
        ["email"]
    );
    let root = fixture("queue-worker-processors").with_file_name("shared-job-name");
    let output = run(&["check", "--root", root.to_str().unwrap()]);
    assert!(output.status.success());
}

#[test]
fn two_queues_that_both_add_a_job_get_a_job_each() {
    for (producer, module) in [("cleanup.ts", "email"), ("sms-cleanup.ts", "sms")] {
        assert_eq!(
            reached_processors("shared-job-both-queues", producer),
            [module],
            "{producer}"
        );
    }
    let root = fixture("queue-worker-processors").with_file_name("shared-job-both-queues");
    let root = root.to_str().unwrap();
    assert!(run(&["check", "--root", root]).status.success());
    // The same rule, from the root that does add to the SMS queue.
    let config = format!("{root}/really-reached.yml");
    let output = run(&["check", "--root", root, "--config", &config]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stdout(&output).contains("sms/processors.ts"));
}

#[test]
fn workers_that_share_a_logger_keep_their_own_processors() {
    let folder = "shared-job-one-worker";
    for (producer, module) in [("cleanup.ts", "email"), ("sms-cleanup.ts", "sms")] {
        assert_eq!(queue_processors(folder, producer), [module], "{producer}");
    }
    let root = fixture("queue-worker-processors").with_file_name(folder);
    let output = run(&["check", "--root", root.to_str().unwrap()]);
    assert!(output.status.success(), "{}", stdout(&output));
}

/// The tests that a change of `changed` selects in the same folder.
fn planned_tests(folder: &str, changed: &str) -> Vec<String> {
    let root = fixture("queue-worker-processors").with_file_name(folder);
    let root = root.to_str().unwrap();
    let command = ["tests", "plan", "vitest", "--changed-file", changed];
    let output = run(&[&command[..], &["--root", root, "--json"]].concat());
    assert!(output.status.success());
    let plan = json(&output);
    assert_eq!(plan["fallback_triggered"], false);
    let tests = plan["selected_tests"].as_array().unwrap().iter();
    tests
        .map(|test| test["test_file"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_module_added_to_a_registry_member_is_linked() {
    let folder = "registry-member";
    for (producer, modules) in [
        ("send-code.ts", &["sms"][..]),
        // The other worker of the file never uses the registry.
        ("send-welcome.ts", &["email"]),
    ] {
        assert_eq!(queue_processors(folder, producer), modules, "{producer}");
    }
    let planned = planned_tests(folder, "sms/processors.ts");
    assert_eq!(planned, ["send-code.test.ts"]);
}

#[test]
fn a_queue_created_in_export_default_reaches_only_its_own_worker() {
    let folder = "default-queue";
    for (producer, test, module) in [
        ("cleanup.ts", "cleanup.test.ts", "email"),
        ("sms-cleanup.ts", "sms-cleanup.test.ts", "sms"),
    ] {
        assert_eq!(reached_processors(folder, producer), [module], "{producer}");
        let changed = format!("{module}/processors.ts");
        assert_eq!(planned_tests(folder, &changed), [test], "{changed}");
    }
}

#[test]
fn a_queue_with_an_unread_name_does_not_count_as_its_neighbour() {
    for (producer, modules) in [
        ("cleanup.ts", &[][..]),
        ("sms-cleanup.ts", &["sms"]),
        ("metered-cleanup.ts", &["sms"]),
    ] {
        let reached = queue_processors("unread-queue-name", producer);
        assert_eq!(reached, modules, "{producer}");
    }
}

#[test]
fn a_job_that_two_queues_share_names_its_queue() {
    let root = fixture("queue-worker-processors").with_file_name("shared-job-both-queues");
    let root = root.to_str().unwrap();
    let report = |args: &[&str]| {
        let output = run(&[args, &["--root", root]].concat());
        assert!(output.status.success(), "{args:?}");
        stdout(&output)
    };
    let pretty = |args: &[&str]| {
        let value: serde_json::Value = serde_json::from_str(&report(args)).unwrap();
        serde_json::to_string_pretty(&value).unwrap()
    };
    let dependencies = ["dependencies", "cleanup.ts", "--format"];
    let outputs = [
        pretty(&[&dependencies[..], &["json"]].concat()),
        report(&[&dependencies[..], &["paths"]].concat()),
        pretty(&["dependents", "queues.ts#cleanup", "--format", "json"]),
    ];
    insta::assert_snapshot!("shared_queue_job_graph", outputs.join("\n"));

    for (job, producers) in [
        ("cleanup", "cleanup.ts\nsms-cleanup.ts\n"),
        ("emails:cleanup", "cleanup.ts\n"),
        ("sms:cleanup", "sms-cleanup.ts\n"),
    ] {
        let target = format!("queues.ts#{job}");
        let found = report(&["dependents", &target, "--symbols", "--format", "paths"]);
        assert_eq!(found, producers, "{job}");
    }
}

#[test]
fn an_unclear_import_reaches_the_job_of_each_queue() {
    let root = fixture("queue-worker-processors").with_file_name("shared-job-imports");
    for (producer, queues) in [
        ("chosen.ts", &[Some("emails"), Some("sms")][..]),
        ("reassigned.ts", &[Some("emails"), Some("sms")]),
        // Only one queue adds this job, so its node stays without a queue.
        ("renamed.ts", &[None]),
    ] {
        let root = root.to_str().unwrap();
        let output = run(&["dependencies", producer, "--root", root, "--format", "json"]);
        let report = json(&output);
        let files = report["files"].as_array().unwrap();
        let jobs = files.iter().filter(|file| file["job"].is_string());
        let found: Vec<_> = jobs.map(|job| job["queueName"].as_str()).collect();
        assert_eq!(found, queues, "{producer}");
    }
}

#[test]
fn an_import_that_does_not_show_its_queue_reaches_every_queue_of_the_file() {
    for (producer, modules) in [
        ("renamed.ts", &["email"][..]),
        ("default.ts", &["sms"]),
        ("reassigned.ts", &["email", "sms"]),
        ("chosen.ts", &["email", "sms"]),
    ] {
        assert_eq!(
            reached_processors("shared-job-imports", producer),
            modules,
            "{producer}"
        );
    }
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
