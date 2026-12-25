use super::*;

#[test]
fn queue_required_options_use_the_selected_config_in_prepared_reports() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/queue-required-config");
    for (directory, default_count, explicit_count) in [("default-on", 1, 0), ("default-off", 0, 1)]
    {
        let root = fixtures.join(directory);
        let standalone = crate::queue_check_json_impl(crate::options::test_json_arg(
            json!({ "root": root }).to_string(),
        ))
        .unwrap();
        let standalone: Value = serde_json::from_str(&standalone).unwrap();
        assert_eq!(standalone.as_array().unwrap().len(), default_count);

        let explicit = crate::queue_check_json_impl(crate::options::test_json_arg(
            json!({ "root": root, "config": "explicit.yml" }).to_string(),
        ))
        .unwrap();
        let explicit: Value = serde_json::from_str(&explicit).unwrap();
        for traversal in [false, true] {
            let mut reports = vec![json!({ "type": "queueCheck" }), json!({ "type": "check" })];
            if traversal {
                reports.push(json!({ "type": "queueEdges" }));
            }
            let output = analyze_project_json_impl(crate::options::test_json_arg(
                json!({ "root": root, "config": root.join("explicit.yml"), "reports": reports })
                    .to_string(),
            ))
            .unwrap();
            let output: Value = serde_json::from_str(&output).unwrap();
            let queue_check = &output["reports"][0]["result"];
            let aggregate = &output["reports"][1]["result"]["queues"];
            assert_eq!(queue_check, aggregate, "{directory}: {output}");
            assert_eq!(queue_check, &explicit, "{directory}: {output}");
            let findings = queue_check.as_array().unwrap();
            assert_eq!(findings.len(), explicit_count, "{directory}: {output}");
            for finding in findings {
                assert_eq!(finding["kind"], "missing-job-option");
                assert_eq!(finding["message"], "job options missing attempts");
            }
        }
    }
}

#[test]
fn queue_unbounded_retention_uses_the_selected_config_in_prepared_reports() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/queue-retention-config");
    for (directory, default_count, explicit_count) in [("default-on", 1, 0), ("default-off", 0, 1)]
    {
        let root = fixtures.join(directory);
        let standalone = crate::queue_check_json_impl(crate::options::test_json_arg(
            json!({ "root": root }).to_string(),
        ))
        .unwrap();
        let standalone: Value = serde_json::from_str(&standalone).unwrap();
        assert_eq!(standalone.as_array().unwrap().len(), default_count);

        let output = analyze_project_json_impl(crate::options::test_json_arg(
            json!({
                "root": root,
                "config": root.join("explicit.yml"),
                "reports": [{ "type": "queueCheck" }, { "type": "check" }]
            })
            .to_string(),
        ))
        .unwrap();
        let output: Value = serde_json::from_str(&output).unwrap();
        let queue_check = &output["reports"][0]["result"];
        let aggregate = &output["reports"][1]["result"]["queues"];
        assert_eq!(queue_check, aggregate, "{directory}: {output}");
        let findings = queue_check.as_array().unwrap();
        assert_eq!(findings.len(), explicit_count, "{directory}: {output}");
        for finding in findings {
            assert_eq!(finding["kind"], "unbounded-job-retention");
        }
    }
}

#[test]
fn queue_job_state_as_record_uses_the_selected_config_in_prepared_reports() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/queue-job-state-config");
    for (directory, default_count, explicit_count) in [("default-on", 1, 0), ("default-off", 0, 1)]
    {
        let root = fixtures.join(directory);
        let standalone = crate::queue_check_json_impl(crate::options::test_json_arg(
            json!({ "root": root }).to_string(),
        ))
        .unwrap();
        let standalone: Value = serde_json::from_str(&standalone).unwrap();
        assert_eq!(standalone.as_array().unwrap().len(), default_count);

        let output = analyze_project_json_impl(crate::options::test_json_arg(
            json!({
                "root": root,
                "config": root.join("explicit.yml"),
                "reports": [{ "type": "queueCheck" }, { "type": "check" }]
            })
            .to_string(),
        ))
        .unwrap();
        let output: Value = serde_json::from_str(&output).unwrap();
        let queue_check = output["reports"][0]["result"].as_array().unwrap();
        let aggregate_queues = output["reports"][1]["result"]["queues"].as_array().unwrap();
        let advisories = output["reports"][1]["result"]["advisories"]
            .as_array()
            .unwrap();
        assert!(aggregate_queues.is_empty(), "{directory}: {output}");
        assert_eq!(queue_check.len(), explicit_count, "{directory}: {output}");
        assert_eq!(advisories.len(), explicit_count, "{directory}: {output}");
        for finding in queue_check {
            assert_eq!(finding["kind"], "job-state-as-record");
            assert_eq!(finding["severity"], "advisory");
        }
        for advisory in advisories {
            assert_eq!(advisory["rule"], "queues-check");
        }
    }
}

#[test]
fn queue_shared_test_scope_respects_include_tests_in_prepared_reports() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/queue-shared-test-scope");
    for (config, expected_retention, expected_advisories) in [
        (None, 1usize, 1usize),
        (Some(root.join("include-test-file.yml")), 2usize, 2usize),
    ] {
        let mut request = json!({
            "root": root,
            "reports": [{ "type": "queueCheck" }, { "type": "check" }]
        });
        if let Some(config) = config {
            request["config"] = json!(config);
        }
        let output =
            analyze_project_json_impl(crate::options::test_json_arg(request.to_string())).unwrap();
        let output: Value = serde_json::from_str(&output).unwrap();
        let queue_check = output["reports"][0]["result"].as_array().unwrap();
        let aggregate_queues = output["reports"][1]["result"]["queues"].as_array().unwrap();
        let advisories = output["reports"][1]["result"]["advisories"]
            .as_array()
            .unwrap();
        assert_eq!(aggregate_queues.len(), expected_retention, "{output}");
        assert_eq!(advisories.len(), expected_advisories, "{output}");
        assert_eq!(
            queue_check.len(),
            expected_retention + expected_advisories,
            "{output}"
        );
    }
}

#[test]
fn queue_policy_not_judged_warnings_match_in_prepared_reports() {
    let fixtures =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check/queue-not-judged");
    for (directory, expected) in [("job-options", 3), ("queue-name", 4), ("job-state", 3)] {
        let root = fixtures.join(directory);
        let standalone = standalone_check_result(&root);
        let prepared = analyze_project_check_result(&root);
        let advisories = standalone["advisories"].as_array().unwrap();
        assert_eq!(advisories.len(), expected, "{directory}: {standalone}");
        assert_eq!(
            prepared["advisories"], standalone["advisories"],
            "{directory}"
        );
        assert_eq!(standalone["warnings"], json!([]), "{directory}");
        assert_eq!(prepared["warnings"], json!([]), "{directory}");
        assert_eq!(standalone["queues"], json!([]), "{directory}");
    }
    let root = fixtures.join("job-options");
    for (config, expected_queues, expected_advisories) in [
        ("unanalyzable-ignore.yml", 0usize, 0usize),
        ("unanalyzable-report.yml", 3usize, 0usize),
    ] {
        let output = analyze_project_json_impl(crate::options::test_json_arg(
            json!({
                "root": root,
                "config": root.join(config),
                "reports": [{ "type": "check" }]
            })
            .to_string(),
        ))
        .unwrap();
        let report = &serde_json::from_str::<Value>(&output).unwrap()["reports"][0]["result"];
        assert_eq!(
            report["queues"].as_array().unwrap().len(),
            expected_queues,
            "{config}: {report}"
        );
        assert_eq!(
            report["advisories"].as_array().unwrap().len(),
            expected_advisories,
            "{config}: {report}"
        );
        assert_eq!(report["warnings"], json!([]), "{config}: {report}");
    }
}

#[test]
fn queue_policies_run_without_globs_in_both_check_reports() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check");
    for (directory, kinds, advisories) in [
        (
            "queue-standalone-options",
            vec!["missing-job-option", "single-flight-ordering"],
            1,
        ),
        (
            "queue-standalone-policies",
            vec!["unbounded-job-retention"],
            2,
        ),
    ] {
        let root = fixtures.join(directory);
        let standalone = standalone_check_result(&root);
        let mut found: Vec<_> = standalone["queues"]
            .as_array()
            .unwrap()
            .iter()
            .map(|finding| finding["kind"].as_str().unwrap())
            .collect();
        found.sort_unstable();
        found.dedup();
        assert_eq!(found, kinds, "{standalone}");
        assert_eq!(
            standalone["advisories"].as_array().unwrap().len(),
            advisories,
            "{standalone}"
        );
        let prepared = analyze_project_check_result(&root);
        for channel in ["queues", "advisories", "warnings"] {
            assert_eq!(prepared[channel], standalone[channel], "{directory}");
        }
    }
}

#[test]
fn queue_retention_call_site_warnings_match_in_prepared_reports() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/queue-retention-call-site");
    let standalone = standalone_check_result(&root);
    let prepared = analyze_project_check_result(&root);
    assert_eq!(
        standalone["queues"].as_array().unwrap().len(),
        3,
        "{standalone}"
    );
    assert_eq!(prepared["queues"], standalone["queues"]);
    let warnings = standalone["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 6, "{standalone}");
    assert_eq!(prepared["warnings"], standalone["warnings"]);
}

#[test]
fn queue_empty_globs_match_in_prepared_reports() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/queue-ast-hop");
    for (directory, config, expected) in [
        ("empty-glob-typescript", ".no-mistakes.yml", 1),
        ("empty-glob-typescript", "fixed.yml", 0),
        ("empty-glob-python", ".no-mistakes.yml", 0),
        ("empty-glob-python", "typo.yml", 1),
        ("empty-glob-directory", ".no-mistakes.yml", 3),
        // Two empty globs, which narrow nothing, and the same three as above.
        ("empty-glob-directory", "dir.yml", 5),
    ] {
        let root = fixtures.join(directory).join("fixture");
        let case = format!("{directory} {config}");
        let options =
            || crate::options::test_json_arg(json!({ "root": root, "config": config }).to_string());
        let standalone = crate::queue_check_json_impl(options()).unwrap();
        let standalone: Value = serde_json::from_str(&standalone).unwrap();
        // The separate `queues` call ignores `config` (#8778), so it is only
        // comparable when the case uses the auto-discovered file.
        let queues = (config == ".no-mistakes.yml").then(|| {
            let queues = crate::queues_json_impl(options()).unwrap();
            serde_json::from_str::<Value>(&queues).unwrap()
        });
        assert_eq!(standalone.as_array().unwrap().len(), expected, "{case}");

        let batch = |types: &[&str]| -> Value {
            let reports = types
                .iter()
                .map(|kind| json!({ "type": kind }))
                .collect::<Vec<_>>();
            let output = analyze_project_json_impl(crate::options::test_json_arg(
                json!({ "root": root, "config": root.join(config), "reports": reports })
                    .to_string(),
            ))
            .unwrap();
            serde_json::from_str::<Value>(&output).unwrap()["reports"].clone()
        };
        for types in [
            &["queueCheck", "queues"][..],
            &["queueCheck", "queues", "queueEdges"][..],
        ] {
            let reports = batch(types);
            assert_eq!(reports[0]["result"], standalone, "{case} {types:?}");
            if let Some(queues) = &queues {
                assert_eq!(&reports[1]["result"], queues, "{case} {types:?}");
            }
        }
        let reports = batch(&["queueCheck", "check"]);
        assert_eq!(reports[0]["result"], standalone, "{case}");
        // Aggregate `check` orders its findings differently.
        let sorted = |findings: &Value| {
            let mut lines: Vec<_> = findings.as_array().unwrap().iter().collect();
            // Not `finding.to_string()`: the two reports write their keys in another order.
            lines.sort_by_key(|finding| {
                ["file", "line", "kind", "job"].map(|key| finding[key].to_string())
            });
            lines.into_iter().cloned().collect::<Vec<_>>()
        };
        let aggregate = &reports[1]["result"]["queues"];
        assert_eq!(sorted(aggregate), sorted(&standalone), "{case}");
        let check = crate::check_json_impl(options()).unwrap();
        let check: Value = serde_json::from_str(&check).unwrap();
        assert_eq!(sorted(&check["queues"]), sorted(&standalone), "{case}");
    }
}

#[test]
fn queue_glob_that_does_not_compile_rejects_every_queue_report() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/queue-ast-hop");
    for (directory, expected) in [
        (
            "invalid-glob-typescript",
            ".no-mistakes.yml:9: projects.jobs.queues.workers[1]: contains invalid glob",
        ),
        (
            "invalid-glob-python",
            ".no-mistakes.yml:6: projects.jobs.queues.enqueues[0]: contains invalid glob",
        ),
    ] {
        let root = fixtures.join(directory).join("fixture");
        let options = || crate::options::test_json_arg(json!({ "root": root }).to_string());
        let batch = |kind: &str| {
            analyze_project_json_impl(crate::options::test_json_arg(
                json!({ "root": root, "reports": [{ "type": kind }] }).to_string(),
            ))
        };
        for (call, result) in [
            ("queueCheck()", crate::queue_check_json_impl(options())),
            ("queues()", crate::queues_json_impl(options())),
            ("queueEdges()", crate::queue_edges_json_impl(options())),
            ("batched queueCheck", batch("queueCheck")),
            ("batched check", batch("check")),
        ] {
            let error = result.unwrap_err().reason;
            assert!(error.contains(expected), "{directory} {call}: {error}");
        }
    }
}

#[test]
fn playwright_test_glob_that_does_not_compile_rejects_every_reader() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/queue-ast-hop");
    for (directory, expected) in [
        (
            "invalid-playwright-test-include",
            ".no-mistakes.yml:5: tests.playwright.testInclude[0]: contains invalid glob `src/[mail.ts`",
        ),
        (
            "invalid-playwright-test-exclude",
            ".no-mistakes.yml:6: tests.playwright.testExclude[0]: contains invalid glob `src/[mail.ts`",
        ),
    ] {
        let root = fixtures.join(directory).join("fixture").canonicalize().unwrap();
        let options = |extra: Value| {
            let mut value = json!({ "root": root });
            for (k, v) in extra.as_object().unwrap() {
                value[k] = v.clone();
            }
            crate::options::test_json_arg(value.to_string())
        };
        let batch = |report: Value| {
            analyze_project_json_impl(options(json!({ "reports": [report] })))
        };
        let mut first_error = None;
        for (call, result) in [
            ("queueCheck()", crate::queue_check_json_impl(options(json!({})))),
            ("queues()", crate::queues_json_impl(options(json!({})))),
            ("queueEdges()", crate::queue_edges_json_impl(options(json!({})))),
            ("queueRelated()", crate::queue_related_json_impl(options(json!({ "files": ["src/mail.ts"] })))),
            ("check()", crate::check_json_impl(options(json!({})))),
            ("playwrightCheck()", crate::playwright_check_json_impl(options(json!({})))),
            ("testsPlan()", crate::tests_plan_json_impl(options(json!({ "framework": "playwright", "changedFiles": ["src/mail.ts"] })))),
            ("dataPw()", crate::data_pw_json_impl(options(json!({ "value": "welcome" })))),
            ("batched queueCheck", batch(json!({ "type": "queueCheck" }))),
            ("batched check", batch(json!({ "type": "check" }))),
            ("batched playwrightCheck", batch(json!({ "type": "playwrightCheck" }))),
            ("batched testsPlan", batch(json!({ "type": "testsPlan", "framework": "playwright", "changedFiles": ["src/mail.ts"] }))),
        ] {
            let error = result.unwrap_err().reason;
            assert_eq!(error.matches(expected).count(), 1, "{directory} {call}: {error}");
            match &first_error {
                Some(first) => assert_eq!(&error, first, "{directory} {call}"),
                None => first_error = Some(error),
            }
        }
    }
}

/// `check()` and the `check` report of `analyzeProject()` keep the findings of
/// the files that parse, and treat the unread file as the CLI does.
#[test]
fn queue_policies_keep_findings_beside_unread_files() {
    let fixtures =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check/queue-unread-files");
    for (directory, findings, incomplete, skipped) in [
        ("javascript-jsx", 3, 0, 0),
        ("unrelated", 7, 0, 2),
        ("names-library", 1, 1, 0),
        ("imports-queue", 1, 1, 0),
        ("imports-default", 1, 1, 0),
        ("read-from", 1, 1, 0),
        ("names-queue", 1, 1, 0),
        ("wrapper-name", 1, 1, 0),
        ("with-globs", 1, 1, 0),
        ("with-globs-imports", 1, 3, 0),
        ("with-globs-languages", 1, 2, 0),
        ("imported-values", 3, 4, 3),
        ("test-files", 1, 0, 1),
        ("namespaces-shared-member", 1, 1, 0),
        ("namespaces-shared-member-unrelated", 2, 0, 1),
    ] {
        let root = fixtures.join(directory);
        let standalone = standalone_check_result(&root);
        let prepared = analyze_project_check_result(&root);
        for report in [&standalone, &prepared] {
            let queues = report["queues"].as_array().unwrap();
            assert_eq!(queues.len(), findings, "{directory}: {report}");
            assert!(
                queues
                    .iter()
                    .any(|finding| finding["file"] == "src/orders.ts"),
                "{directory}: {report}"
            );
            let failures = report["incomplete"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|failure| failure["consumer"] == "queues")
                .count();
            assert_eq!(failures, incomplete, "{directory}: {report}");
            let warnings = report["warnings"].as_array().unwrap();
            let named = warnings
                .iter()
                .filter(|warning| warning.as_str().unwrap().contains("does not parse"))
                .count();
            assert_eq!(named, skipped, "{directory}: {report}");
        }
        for channel in ["queues", "advisories", "warnings", "incomplete"] {
            assert_eq!(prepared[channel], standalone[channel], "{directory}");
        }
    }
}

/// Each `check` report of a batch reads a `.js` file with JSX for the factories of
/// its own configuration.
#[test]
fn queue_factories_of_one_report_stay_out_of_another_in_javascript_jsx() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/queue-unread-files/javascript-jsx-factories");
    let jobs = |report: &Value| {
        let mut jobs = report["queues"]
            .as_array()
            .unwrap()
            .iter()
            .map(|finding| finding["job"].as_str().unwrap().to_string())
            .collect::<Vec<_>>();
        jobs.sort_unstable();
        jobs
    };
    let expected = [
        ("enqueue-job.yml", ["place", "retry"]),
        ("send-job.yml", ["notify", "place"]),
    ];
    for (config, expected) in expected {
        let options = json!({ "root": root, "config": config }).to_string();
        let alone = crate::check_json_impl(crate::options::test_json_arg(options)).unwrap();
        let alone: Value = serde_json::from_str(&alone).unwrap();
        assert_eq!(jobs(&alone), expected, "{config}: {alone}");
    }
    let reports = expected.map(|(config, _)| json!({ "type": "check", "config": config }));
    let options = json!({ "root": root, "reports": reports }).to_string();
    let batch = analyze_project_json_impl(crate::options::test_json_arg(options)).unwrap();
    let batch: Value = serde_json::from_str(&batch).unwrap();
    for (index, (config, expected)) in expected.into_iter().enumerate() {
        let report = &batch["reports"][index]["result"];
        assert_eq!(jobs(report), expected, "{config}: {batch}");
    }
}
