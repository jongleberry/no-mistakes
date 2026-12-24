use super::common::{fixture, has_queue_job_with_via, run_json};

#[test]
fn each_worker_links_only_its_own_processors_module() {
    let root = fixture("worker-processors");
    for (module, own, other) in [
        ("email/processors.ts", "sendWelcome", "sendCode"),
        ("sms/processors.ts", "sendCode", "sendWelcome"),
    ] {
        let dependents = run_json(
            &root,
            &[
                "dependents",
                "--relationship",
                "queue",
                "--depth",
                "1",
                module,
            ],
        );
        assert!(
            has_queue_job_with_via(&dependents, "queues.ts", own, "queue-worker"),
            "{module}: {dependents}"
        );
        assert!(
            !has_queue_job_with_via(&dependents, "queues.ts", other, "queue-worker"),
            "{module}: {dependents}"
        );

        let plan = run_json(
            &root,
            &["tests", "plan", "vitest", "--changed-file", module],
        );
        let selected: Vec<_> = plan["selected_tests"]
            .as_array()
            .expect("selected tests")
            .iter()
            .map(|test| test["test_file"].as_str().expect("test file"))
            .collect();
        assert_eq!(selected, ["producer.test.ts"], "{plan}");
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
    }
}
