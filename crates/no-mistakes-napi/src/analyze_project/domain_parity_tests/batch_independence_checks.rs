//! `check` findings and report options, next to other reports.

use super::*;

#[test]
fn check_findings_do_not_depend_on_opt_in_graph_reports() {
    let (_fixture, root) = fixture_project();
    for config in ["graph-rule.yml", "import-rule.yml"] {
        let expected = check_alone(&root, config);
        assert!(!expected["rules"].as_array().unwrap().is_empty());
        for report in [
            json!({"type": "flow", "target": "src/direct.ts"}),
            json!({"type": "effects", "kind": "fetch", "entry": "web/app/page.tsx"}),
            json!({"type": "rscCallers", "component": "web/app/orders-button.tsx"}),
            json!({"type": "symbols", "files": ["src/server/db.ts"], "mode": "signature-impact", "symbol": "save"}),
            json!({"type": "dependents", "files": ["src/server/db.ts#save"]}),
            json!({"type": "dependents", "files": ["src/server/db.ts"], "includeSymbols": true}),
            json!({"type": "dependencies", "files": ["src/direct.ts"], "relationships": ["call"]}),
            json!({"type": "dependents", "files": ["src/server/db.ts"], "relationships": ["route-import"]}),
            json!({"type": "dependents", "files": ["src/server/db.ts"]}),
        ] {
            let alone = batch(&root, config, vec![report.clone()]);
            let mixed = batch(
                &root,
                config,
                vec![json!({"type": "check"}), report.clone()],
            );
            assert_eq!(mixed[0], expected, "{config}: check next to {report}");
            assert_eq!(mixed[1], alone[0], "{config}: {report}");
        }
    }
}

#[test]
fn traversal_reports_accept_their_own_config() {
    let root = analysis_fixture("codebase-intel");
    let sender = "packages/api/src/send-email.mts";
    let worker = "packages/api/src/worker.mts";
    for (kind, file) in [
        ("dependencies", sender),
        ("dependents", worker),
        ("related", worker),
    ] {
        let report = json!({"type": kind, "files": [file], "relationships": ["queue"]});
        let configured = batch(&root, ".no-mistakes.yml", vec![report.clone()]);
        let default = batch(&root, "no-queue-config.yml", vec![report.clone()]);
        assert_ne!(configured, default, "the config must change {kind}");
        let mut own = report.clone();
        own["config"] = json!(".no-mistakes.yml");
        let mixed = batch(&root, "no-queue-config.yml", vec![own, report]);
        assert_eq!(mixed, [configured, default].concat(), "{kind}");
    }
}

#[test]
fn traversal_reports_still_reject_wrong_options() {
    let root = analysis_fixture("codebase-intel");
    for (option, value, expected) in [
        ("config", json!(1), "config must be a string"),
        (
            "confg",
            json!("no-queue-config.yml"),
            "unknown field `confg`",
        ),
    ] {
        let mut report = json!({"type": "dependents", "files": ["packages/api/src/emails.mts"]});
        report[option] = value;
        let error =
            analyze_project_json_impl(json!({"root": root, "reports": [report]})).unwrap_err();
        assert!(error.reason.contains(expected), "{error}");
    }
}

/// The queue report names the broken file instead of returning rows without it,
/// although `check` alone returns here. The way out is a call for each report.
#[test]
fn a_queue_report_rejects_a_batch_whose_check_does_not_read_the_broken_file() {
    let root =
        no_mistakes::test_support::rule_fixture_root("no-raw-ephemeral-port").join("allow-audit");
    let queues = json!({"type": "queueEdges"});
    let reports = json!([{"type": "check"}, queues]);
    let error = analyze_project_json_impl(json!({"root": root, "reports": reports})).unwrap_err();
    assert!(error.reason.contains("broken.ts"), "{error}");

    let config = ".no-mistakes.yml";
    let check = check_alone(&root, config);
    assert_eq!(check["advisories"][0]["target"], "clean.py");
    let edges = separate(&root, config, crate::queue_edges_json_impl, &queues);
    assert_eq!(edges, json!([]));
}
