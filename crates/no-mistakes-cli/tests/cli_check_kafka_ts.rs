use std::path::PathBuf;
use std::process::Command;

fn fixture(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
        .canonicalize()
        .unwrap()
}

fn run(root: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--lock-timeout", "0"])
        .args(args)
        .args(["--format", "json", "--root"])
        .arg(root)
        .output()
        .unwrap()
}

#[test]
fn typescript_positional_send_does_not_report_unmatched_kafka_producer() {
    let root = fixture("test-cases/queue-ast-hop/kafka-ts-send-string/fixture");
    let check_output = run(&root, &["queues", "check"]);
    assert!(
        check_output.status.success(),
        "{}",
        String::from_utf8_lossy(&check_output.stderr)
    );
    let findings: serde_json::Value = serde_json::from_slice(&check_output.stdout).unwrap();
    assert_eq!(findings, serde_json::json!([]));
    let edges_output = run(&root, &["queues", "edges"]);
    assert!(
        edges_output.status.success(),
        "{}",
        String::from_utf8_lossy(&edges_output.stderr)
    );
    let edges: Vec<serde_json::Value> = serde_json::from_slice(&edges_output.stdout).unwrap();
    let mut pairs: Vec<_> = edges
        .iter()
        .map(|e| {
            (
                e["kind"].as_str().unwrap(),
                e["from"].as_str().unwrap(),
                e["to"].as_str().unwrap(),
            )
        })
        .collect();
    pairs.sort_unstable();
    assert_eq!(
        pairs,
        vec![
            (
                "queue-enqueue",
                "src/api/kafkajs-producer.ts",
                "default#order.kafkajs"
            ),
            ("queue-enqueue", "src/api/mixed.ts", "default#order.mixed"),
            (
                "queue-enqueue",
                "src/api/orders-ctor.ts",
                "default#order.nest"
            ),
            (
                "queue-enqueue",
                "src/api/orders-inherited.ts",
                "default#order.inherited"
            ),
            (
                "queue-enqueue",
                "src/api/orders-init.ts",
                "default#order.on_init"
            ),
            (
                "queue-enqueue",
                "src/api/orders-inject.ts",
                "default#order.injected"
            ),
            (
                "queue-enqueue",
                "src/api/orders-widened.ts",
                "default#order.as_proxy"
            ),
            (
                "queue-enqueue",
                "src/api/orders-widened.ts",
                "default#order.satisfies"
            ),
            (
                "queue-worker",
                "default#order.as_proxy",
                "src/work/consumer.ts"
            ),
            (
                "queue-worker",
                "default#order.inherited",
                "src/work/consumer.ts"
            ),
            (
                "queue-worker",
                "default#order.injected",
                "src/work/consumer.ts"
            ),
            (
                "queue-worker",
                "default#order.kafkajs",
                "src/work/consumer.ts"
            ),
            (
                "queue-worker",
                "default#order.mixed",
                "src/work/consumer.ts"
            ),
            ("queue-worker", "default#order.nest", "src/work/consumer.ts"),
            (
                "queue-worker",
                "default#order.on_init",
                "src/work/consumer.ts"
            ),
            (
                "queue-worker",
                "default#order.satisfies",
                "src/work/consumer.ts"
            ),
        ]
    );
}

#[test]
fn typescript_unanalyzable_kafka_receivers_withhold_only_kafka_workers_and_keep_graph_edges() {
    let root = fixture("test-cases/queue-ast-hop/kafka-ts-unanalyzable/fixture");
    let check = run(&root, &["queues", "check", "--include-diagnostics"]);
    assert_eq!(check.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&check.stdout).unwrap();
    let jobs: Vec<_> = report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["kind"].as_str().unwrap(),
                f["queueName"].as_str().unwrap(),
                f["job"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        jobs,
        vec![
            ("unmatched-worker", "unrelated-bull", "order.reexport"),
            ("unmatched-worker", "default", "order.orphan"),
        ]
    );
    let diag_files: Vec<_> = report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| (d["file"].as_str().unwrap(), d["line"].as_u64().unwrap()))
        .collect();
    assert_eq!(
        diag_files,
        vec![
            ("src/api/imported-client.ts", 4),
            ("src/api/imported-client.ts", 6),
            ("src/api/reexport.ts", 7),
            ("src/api/remote-sub.ts", 5),
            ("src/api/spread-and-shapes.ts", 9),
            ("src/api/spread-and-shapes.ts", 13),
            ("src/api/untyped-client.ts", 2),
            ("src/api/untyped-client.ts", 13),
            ("src/work/orders.ts", 21),
        ]
    );
    let agg = run(&root, &["check"]);
    assert_eq!(agg.status.code(), Some(1));
    let agg_json: serde_json::Value = serde_json::from_slice(&agg.stdout).unwrap();
    let agg_jobs: Vec<_> = agg_json["queues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["kind"].as_str().unwrap(),
                f["queueName"].as_str().unwrap(),
                f["job"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(agg_jobs, jobs);
    let advisories: Vec<_> = agg_json["advisories"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["rule"] == "queues-check")
        .map(|a| (a["file"].as_str().unwrap(), a["line"].as_u64().unwrap()))
        .collect();
    assert_eq!(advisories, diag_files);

    // Dependency graph keeps possible edges for undecided receivers and omits HTTP replies.
    let deps = run(
        &root,
        &[
            "dependents",
            "src/work/orders.ts",
            "--relationship",
            "queue",
            "--depth",
            "2",
        ],
    );
    assert!(
        deps.status.success(),
        "{}",
        String::from_utf8_lossy(&deps.stderr)
    );
    let deps_text = String::from_utf8_lossy(&deps.stdout);
    for expected in [
        "src/api/reexport.ts",
        "src/api/remote-sub.ts",
        "src/api/imported-client.ts",
        "src/api/untyped-client.ts",
        "src/api/spread-and-shapes.ts",
        "src/api/sub-spread-producer.ts",
    ] {
        assert!(
            deps_text.contains(expected),
            "missing {expected} in {deps_text}"
        );
    }
    assert!(!deps_text.contains("src/api/http-reply.ts"), "{deps_text}");
}

#[test]
fn typescript_kafka_members_and_computed_keys_keep_possible_queue_edges() {
    let root = fixture("test-cases/queue-ast-hop/kafka-ts-members/fixture");
    let check = run(&root, &["queues", "check", "--include-diagnostics"]);
    let report: serde_json::Value = serde_json::from_slice(&check.stdout).unwrap();
    assert_eq!(report["findings"], serde_json::json!([]), "{report}");
    let lines: Vec<_> = report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| (d["file"].as_str().unwrap(), d["line"].as_u64().unwrap()))
        .collect();
    assert_eq!(
        lines,
        vec![
            ("src/api/send.ts", 14),
            ("src/api/send.ts", 15),
            ("src/api/send.ts", 16),
            ("src/api/send.ts", 18),
            ("src/api/send.ts", 20),
            ("src/api/send.ts", 25),
            ("src/work/listen.ts", 5),
            ("src/work/listen.ts", 6),
        ]
    );
    for args in [
        &["queues", "edges"][..],
        &[
            "queues",
            "related",
            "src/api/send.ts",
            "--direction",
            "deps",
        ],
    ] {
        let output = run(&root, args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let edges: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
        for name in [
            "local",
            "module",
            "object",
            "field",
            "factory",
            "send",
            "subscribe",
            "list",
        ] {
            let job = format!("default#orders.{name}");
            assert!(
                edges
                    .iter()
                    .any(|e| e["from"] == "src/api/send.ts" && e["to"] == job),
                "{args:?} {job}: {edges:?}"
            );
            assert!(
                edges
                    .iter()
                    .any(|e| e["from"] == job && e["to"] == "src/work/listen.ts"),
                "{args:?} {job}: {edges:?}"
            );
        }
    }
}

fn assert_unmatched_workers(args: &[&str], expected: &[(&str, &str, u64)]) {
    let root = fixture("test-cases/lang-frontends/kafka-internal/fixture");
    let output = run(&root, args);
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let findings = report.get("queues").unwrap_or(&report).as_array().unwrap();
    let jobs: Vec<_> = findings
        .iter()
        .map(|f| {
            assert_eq!(f["kind"], "unmatched-worker");
            (
                f["file"].as_str().unwrap(),
                f["job"].as_str().unwrap(),
                f["line"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(jobs, expected, "{args:?}");
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn kafka_internal_topics_only_exempt_broker_consumers() {
    for args in [&["queues", "check"][..], &["check"]] {
        assert_unmatched_workers(
            args,
            &[
                ("consumer.go", "__consumer_offsets_backup", 9),
                ("consumer.go", "orders", 12),
                ("listen.ts", "events", 4),
                ("tasks.go", "__consumer_offsets", 0),
            ],
        );
    }
}

#[test]
fn kafka_workers_without_enqueues_keep_subscription_lines() {
    assert_unmatched_workers(
        &["queues", "check", "--config", "workers.yml"],
        &[
            ("consumer.go", "__consumer_offsets_backup", 9),
            ("consumer.go", "paired", 9),
            ("consumer.go", "orders", 12),
            ("listen.ts", "events", 4),
        ],
    );
}

#[test]
fn kafka_internal_topics_keep_matched_edges() {
    let root = fixture("test-cases/lang-frontends/kafka-internal/fixture");
    let output = run(&root, &["queues", "edges", "--config", "paired.yml"]);
    assert!(output.status.success());
    let edges: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(edges.len(), 6);
    for topic in ["default#__consumer_offsets", "default#__transaction_state"] {
        assert!(edges
            .iter()
            .any(|e| e["from"] == "send.ts" && e["to"] == topic));
        for worker in ["consumer.go", "listen.ts"] {
            assert!(edges
                .iter()
                .any(|e| e["from"] == topic && e["to"] == worker));
        }
    }
}
