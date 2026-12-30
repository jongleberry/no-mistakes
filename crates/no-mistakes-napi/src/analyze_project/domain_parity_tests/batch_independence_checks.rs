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

#[test]
fn queue_queries_keep_a_check_that_does_not_read_the_broken_file() {
    let root =
        no_mistakes::test_support::rule_fixture_root("no-raw-ephemeral-port").join("allow-audit");
    let queues = json!({"type": "queueEdges"});
    let config = ".no-mistakes.yml";
    let mixed = batch(&root, config, vec![json!({"type":"check"}), queues.clone()]);
    let check = check_alone(&root, config);
    assert_eq!(check["advisories"][0]["target"], "clean.py");
    let edges = separate(&root, config, crate::queue_edges_json_impl, &queues);
    assert_eq!(edges, json!([]));
    assert_eq!(mixed[0], check);
    assert_eq!(mixed[1], edges);
}

#[test]
fn role_edges_stay_out_of_check_and_flow() {
    let root = analysis_fixture("import-target-roles").join("split");
    let config = "rules.yml";
    let dependencies = json!({"type":"dependencies","files":["value.ts"]});
    let check = json!({"type":"check"});
    let alone = batch(&root, config, vec![check.clone()]);
    assert_eq!(alone[0]["rules"], json!([]));
    let lazy = json!({"type":"dependencies","files":["value.ts"],"relationships":["import"]});
    let mixed = batch(&root, config, vec![check.clone(), lazy]);
    assert_eq!(mixed[0], alone[0]);
    let lazy_files = &mixed[1]["files"];
    let mixed = batch(&root, config, vec![check, dependencies.clone()]);
    assert_eq!(lazy_files, &mixed[1]["files"]);
    assert_eq!(mixed[0], alone[0]);
    assert!(
        mixed[1]["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["path"] == "foo.d.ts" && entry["roles"] == json!(["compiler"])),
        "{mixed:?}"
    );

    let flow =
        json!({"type":"flow","target":"value.ts","direction":"deps","relationships":["import"]});
    let alone = batch(&root, config, vec![flow.clone()]);
    let mixed = batch(&root, config, vec![dependencies, flow]);
    assert_eq!(mixed[1], alone[0]);
    assert!(mixed[0]["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| entry["path"] == "foo.d.ts"));
}

#[test]
fn role_edges_do_not_change_effects_rsc_or_queue_reports() {
    let (_fixture, root) = fixture_project();
    let config = "no-rules.yml";
    let dependencies = json!({"type":"dependencies","files":["src/direct.ts"]});
    for report in [
        json!({"type":"effects","kind":"fetch","entry":"web/app/page.tsx"}),
        json!({"type":"rscCallers","component":"web/app/orders-button.tsx"}),
        json!({"type":"queues"}),
        json!({"type":"queueEdges"}),
        json!({"type":"queueRelated","files":["api/queue.ts"],"direction":"deps"}),
        json!({"type":"queueCheck"}),
    ] {
        let alone = batch(&root, config, vec![report.clone()]);
        let mixed = batch(&root, config, vec![report.clone(), dependencies.clone()]);
        assert_eq!(mixed[0], alone[0], "{report}");
    }
}

#[test]
fn jsdoc_roles_survive_a_batched_check() {
    let root = analysis_fixture("import-target-roles").join("jsdoc");
    let check = json!({"type":"check"});
    let alone = batch(&root, "rules.yml", vec![check.clone()]);
    assert_eq!(alone[0]["rules"], json!([]));
    let mixed = batch(
        &root,
        "rules.yml",
        vec![
            check,
            json!({"type":"dependencies","files":["main.js"]}),
            json!({"type":"resolveCheck","file":"main.js"}),
        ],
    );
    assert_eq!(mixed[0], alone[0]);
    let files = mixed[1]["files"].as_array().unwrap();
    for (path, roles) in [
        ("model.js", json!(["compiler"])),
        ("value.js", json!(["compiler", "runtime"])),
    ] {
        assert!(
            files
                .iter()
                .any(|file| file["path"] == path && file["roles"] == roles),
            "{mixed:?}"
        );
    }
    assert!(mixed[2]["imports"]
        .as_array()
        .unwrap()
        .iter()
        .any(|row| row["compilerTarget"] == "model.js" && row.get("runtimeTarget").is_none()));
}
