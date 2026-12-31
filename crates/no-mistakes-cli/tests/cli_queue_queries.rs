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
    let command = [
        "tests",
        "plan",
        "vitest",
        "--full-suite-threshold=off",
        "--changed-file",
        changed,
    ];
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

#[test]
fn queue_processor_path_links_only_the_resolved_processor() {
    let root = fixture("queue-processor-path");
    for query in [
        vec!["edges"],
        vec!["related", "loom.ts", "--direction", "deps"],
    ] {
        let mut args = vec!["queues"];
        args.extend(query);
        args.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
        let output = run(&args);
        assert!(output.status.success());
        let edges = json(&output);
        let edges = edges.as_array().unwrap();
        assert_eq!(edges.len(), 9);
        assert_eq!(edges[0]["kind"], "queue-enqueue");
        let workers: Vec<_> = edges
            .iter()
            .filter(|edge| edge["kind"] == "queue-worker")
            .map(|edge| (edge["from"].as_str().unwrap(), edge["to"].as_str().unwrap()))
            .collect();
        assert_eq!(
            workers,
            [
                ("loom.ts#bleach", "dye.ts"),
                ("loom.ts#bleach", "finish.ts"),
                ("loom.ts#bleach", "forward.ts"),
                ("loom.ts#bleach", "join.ts"),
                ("loom.ts#bleach", "mixed.ts"),
                ("loom.ts#bleach", "namespace.ts"),
                ("loom.ts#bleach", "spawn.ts"),
                ("loom.ts#bleach", "vat.ts"),
            ]
        );
        let warnings = String::from_utf8_lossy(&output.stderr);
        assert!(warnings.contains("dye.ts:3 cannot resolve queue worker processor"));
        // Both barrels select factory.ts's iron-only processor. Neither
        // local default can lend its dispatch to the selected export.
        for line in [17, 19] {
            assert!(!warnings.contains(&format!("dye.ts:{line} ")), "{warnings}");
        }
        for line in [4, 5, 16, 34] {
            assert!(warnings.contains(&format!("dye.ts:{line} cannot determine job dispatch")));
        }
        for line in [7, 15, 26, 31] {
            assert!(warnings.contains(&format!("dye.ts:{line} cannot determine queue processor")));
        }
        assert!(!warnings.contains("dynamic or unresolved queue producer"));
        assert!(!warnings.contains("dye.ts:23 "));
        assert!(!warnings.contains("dye.ts:25 "));
        assert!(!warnings.contains("dye.ts:28 "));
        assert!(warnings.contains("dye.ts:33 cannot resolve queue worker processor"));
        assert!(!warnings.contains("dynamic or unresolved queue worker"));
        assert!(!warnings.contains("spawn.ts:5 "));
    }
}

#[test]
fn queue_local_default_selects_only_the_exported_processor() {
    let root = fixture("queue-local-default");
    let options = ["--root", root.to_str().unwrap(), "--format", "json"];
    for mut args in [
        vec!["queues", "edges"],
        vec!["queues", "related", "loom.ts", "--direction", "deps"],
    ] {
        args.extend(options);
        let output = run(&args);
        assert!(output.status.success());
        let edges = json(&output);
        let workers: Vec<_> = edges
            .as_array()
            .unwrap()
            .iter()
            .filter(|edge| edge["kind"] == "queue-worker")
            .map(|edge| (edge["from"].as_str().unwrap(), edge["to"].as_str().unwrap()))
            .collect();
        assert_eq!(
            workers,
            [
                ("loom.ts#bleach", "alias.ts"),
                ("loom.ts#bleach", "late.ts"),
                ("loom.ts#bleach", "processor.ts")
            ]
        );
        let warnings = String::from_utf8_lossy(&output.stderr);
        assert!(!warnings.contains("worker.ts:5 "), "{warnings}");
        assert!(!warnings.contains("worker.ts:4 "));
        assert!(!warnings.contains("worker.ts:7 "));
    }
    let mut args = vec!["queues", "check"];
    args.extend(options);
    let output = run(&args);
    assert_eq!(output.status.code(), Some(1));
    let findings = json(&output);
    assert_eq!(findings.as_array().unwrap().len(), 3);
    assert_eq!(findings[0]["kind"], "unmatched-producer");
    assert_eq!(findings[0]["job"], "wash");
    assert_eq!(findings[1]["kind"], "unmatched-worker");
    assert_eq!(findings[1]["line"], 5);
    assert_eq!(findings[1]["job"], "iron");
    assert_eq!(findings[2]["kind"], "unmatched-worker");
    assert_eq!(findings[2]["job"], "rinse");
}

#[test]
fn glide_job_sources_link_only_to_their_own_worker() {
    let root = fixture("glide-job-sources");
    let output = run(&[
        "queues",
        "edges",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success());
    let edges = json(&output);
    let edges = edges.as_array().unwrap();
    assert_eq!(edges.len(), 12);
    for job in ["label", "poster", "proof", "summary", "book", "page"] {
        let node = format!("send.ts#{job}");
        let worker = if job == "page" {
            "layout.ts"
        } else {
            "print.ts"
        };
        assert!(
            edges.contains(&serde_json::json!({"from":"send.ts","to":node,"kind":"queue-enqueue"}))
        );
        assert!(edges.contains(&serde_json::json!({"from":node,"to":worker,"kind":"queue-worker"})));
    }
}

#[test]
fn glide_flow_spreads_keep_literal_jobs_and_apply_static_overrides() {
    let root = fixture("glide-flow-spreads");
    let output = run(&[
        "queues",
        "edges",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success());
    let edges = json(&output);
    let edges = edges.as_array().unwrap();
    assert_eq!(edges.len(), 8, "{edges:?}");
    for job in ["render", "cover", "page", "index"] {
        let node = format!("send.ts#{job}");
        let worker = if job == "render" {
            "print.ts"
        } else {
            "layout.ts"
        };
        assert!(
            edges.contains(&serde_json::json!({"from":"send.ts","to":node,"kind":"queue-enqueue"}))
        );
        assert!(edges.contains(&serde_json::json!({"from":node,"to":worker,"kind":"queue-worker"})));
    }
}

#[test]
fn glide_flow_computed_keys_keep_earlier_literals_and_children() {
    let root = fixture("glide-flow-computed");
    let output = run(&[
        "queues",
        "edges",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success());
    assert_eq!(
        json(&output),
        serde_json::json!([
            {"from":"send.ts","to":"send.ts#cover","kind":"queue-enqueue"},
            {"from":"send.ts","to":"send.ts#render","kind":"queue-enqueue"},
            {"from":"send.ts#cover","to":"layout.ts","kind":"queue-worker"},
            {"from":"send.ts#render","to":"print.ts","kind":"queue-worker"}
        ])
    );
}
