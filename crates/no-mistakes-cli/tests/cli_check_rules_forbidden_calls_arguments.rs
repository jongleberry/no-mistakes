use crate::git_tracked_rule;
use serde_json::Value;
use std::process::Command;

#[test]
fn argument_predicates_report_live_calls_and_keep_fixture_launches_allowed() {
    let root = git_tracked_rule::materialize_rule("forbidden-calls", "argument-predicates");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(root.path())
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{:?}", output);
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 2, "{report:#?}");
    assert_eq!(
        findings
            .iter()
            .map(|f| f["line"].as_u64().unwrap())
            .collect::<Vec<_>>(),
        vec![14, 15]
    );
    for finding in findings {
        assert_eq!(finding["file"], "repro.mjs");
        assert_eq!(
            finding["target"],
            "module export `node:child_process#execFile`"
        );
        assert!(finding["message"]
            .as_str()
            .unwrap()
            .contains("no-live-analyzer-from-tests"));
    }
    let allowed = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(root.path())
        .arg("--config")
        .arg(root.path().join("escape-ignore.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert!(allowed.status.success(), "{:?}", allowed);
    let report: Value = serde_json::from_slice(&allowed.stdout).unwrap();
    assert_eq!(report["rules"], serde_json::json!([]));
}

#[test]
fn forbidden_calls_spread_prefix_check_json_snapshot() {
    let root =
        crate::check_json_snapshot::rules_path("forbidden-calls", "argument-predicates", "fixture");
    let report = crate::check_json_snapshot::assert_saved_fixture_report(
        "forbidden_calls_spread_prefix",
        &[("configured", root.clone(), root.join("spread.yml"))],
        &[],
        &[],
    );
    let findings = report["configured"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["line"], 1);
}

#[test]
fn component_arguments_match_typescript_under_both_unknown_policies() {
    let root =
        crate::check_json_snapshot::rules_path("forbidden-calls", "component-arguments", "fixture");
    let report = crate::check_json_snapshot::assert_saved_fixture_report(
        "forbidden_calls_component_arguments",
        &[
            ("default", root.clone(), root.join(".no-mistakes.yml")),
            ("ignore", root.clone(), root.join("ignore.yml")),
        ],
        &[],
        &[],
    );
    for policy in ["default", "ignore"] {
        let sites = report[policy]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|finding| {
                (
                    finding["file"].as_str().unwrap(),
                    finding["line"].as_u64().unwrap(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(
            sites,
            [
                ("Panel.astro", 5),
                ("Panel.svelte", 5),
                ("Panel.vue", 5),
                ("entry.ts", 7)
            ]
        );
    }
}

#[test]
fn component_script_gaps_and_mdx_calls_follow_selected_policy() {
    let root =
        crate::check_json_snapshot::rules_path("forbidden-calls", "component-gaps", "fixture");
    let cases = [
        "check",
        "calls",
        "direct",
        "dependencies",
        "package",
        "browser",
    ]
    .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    let results = crate::check_json_snapshot::assert_saved_fixture_report(
        "component_script_gaps_and_mdx_calls",
        &cases,
        &[],
        &[],
    );
    let browser = &results["browser"]["report"];
    let gaps = browser["advisories"].as_array().unwrap();
    assert_eq!(gaps.len(), 2);
    assert!(gaps.iter().all(|gap| gap["file"] == "src/Missing.astro"));
    let known = browser["rules"].as_array().unwrap();
    assert_eq!(known.len(), 2);
    assert!(known
        .iter()
        .any(|finding| finding["file"] == "src/local.ts"));
    assert!(known
        .iter()
        .any(|finding| finding["target"] == "example-api"));
    let findings = &results["check"]["report"]["rules"];
    assert_eq!(findings[0]["file"], "Page.mdx");
    assert_eq!(findings[0]["line"], 6);
    assert_eq!(findings.as_array().unwrap().len(), 6);
    assert_eq!(
        results["direct"]["report"]["advisories"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    assert_eq!(results["package"]["report"]["rules"], serde_json::json!([]));
}

#[test]
fn component_reach_keeps_call_depth_independent_of_imports() {
    let root =
        crate::check_json_snapshot::rules_path("forbidden-calls", "component-reach", "fixture");
    let cases = [
        "reachable",
        "capped",
        "two",
        "broken",
        "attributes",
        "lazy",
        "loaded",
        "idle",
    ]
    .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    let results = crate::check_json_snapshot::assert_saved_fixture_report(
        "component_call_reach",
        &cases,
        &[],
        &[],
    );
    let sites = |case: &str| {
        results[case]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|rule| {
                (
                    rule["file"].as_str().unwrap(),
                    rule["line"].as_u64().unwrap(),
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        sites("reachable"),
        [("view.ts", 2), ("view.ts", 5), ("view.ts", 9)]
    );
    assert_eq!(sites("capped"), [("view.ts", 2)]);
    assert!(sites("idle").is_empty());
    assert!(sites("lazy").is_empty());
    assert_eq!(sites("loaded"), [("view.ts", 2)]);
    assert_eq!(sites("two"), [("view.ts", 2), ("view.ts", 5)]);
    assert_eq!(sites("broken"), [("Broken.vue", 1)]);
    assert_eq!(sites("attributes"), [("Page.mdx", 3), ("Page.mdx", 5)]);
}

#[test]
fn external_component_script_filters() {
    let root =
        crate::check_json_snapshot::rules_path("forbidden-calls", "component-filters", "fixture");
    let cases = [
        "both",
        "neither",
        "component",
        "script",
        "direct",
        "asset",
        "import-type",
        "import",
    ]
    .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    let results = crate::check_json_snapshot::assert_saved_fixture_report(
        "external_component_script_filters",
        &cases,
        &[],
        &[],
    );
    let files = |name: &str, field: &str| {
        let mut names = results[name]["report"][field]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["file"].as_str().unwrap())
            .collect::<Vec<_>>();
        names.sort_unstable();
        names
    };
    for name in ["both", "script"] {
        assert_eq!(files(name, "rules"), ["entry.ts", "scripts/view.ts"]);
    }
    assert_eq!(files("direct", "rules"), ["scripts/view.ts"]);
    for name in ["direct", "script"] {
        assert_eq!(
            files(name, "advisories"),
            ["scripts/broken.ts", "scripts/missing.ts"]
        );
    }
    for name in ["component", "neither"] {
        assert_eq!(files(name, "rules"), ["entry.ts"]);
        assert!(files(name, "advisories").is_empty());
    }
    for name in ["asset", "import-type"] {
        assert_eq!(files(name, "advisories"), ["Inline.vue"]);
    }
    assert_eq!(
        files("import", "advisories"),
        ["Broken.vue", "Inline.vue", "Missing.vue"]
    );
}

#[test]
fn external_component_import_queries_agree() {
    let root =
        crate::check_json_snapshot::rules_path("forbidden-calls", "component-gaps", "fixture");
    for (command, file, expected) in [
        ("dependencies", "External.vue", "external.ts"),
        ("dependents", "external.ts", "External.vue"),
        ("dependencies", "Standalone.vue", "standalone.ts"),
        ("dependents", "standalone.ts", "Standalone.vue"),
    ] {
        let query = |file: &str, extra: &[&str]| {
            let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
                .current_dir(&root)
                .args([
                    "--lock-timeout",
                    "0",
                    command,
                    file,
                    "--root",
                    ".",
                    "--format",
                    "json",
                ])
                .args(extra)
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            serde_json::from_slice::<Value>(&output.stdout).unwrap()
        };
        let full = query(file, &[]);
        let imports = query(file, &["--relationship", "import"]);
        let import_edges: Vec<_> = full["files"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| item["via"] == serde_json::json!(["import"]))
            .cloned()
            .collect();
        assert_eq!(imports["files"], Value::Array(import_edges));
        assert!(
            imports["files"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["path"] == expected
                    && item["via"] == serde_json::json!(["import"])
                    && item["roles"] == serde_json::json!(["runtime"])),
            "{imports}"
        );
        if command == "dependencies" {
            assert_eq!(
                imports["files"][1],
                serde_json::json!({"module":"example-api","depth":2,"via":["import"]})
            );
            assert_eq!(imports["diagnostics"], serde_json::json!([]));
        }
        if file == "External.vue" {
            let missing = query("Missing.vue", &["--relationship", "import"]);
            assert_eq!(
                missing["diagnostics"],
                query("Missing.vue", &[])["diagnostics"]
            );
            assert_eq!(missing["diagnostics"][0]["file"], "Missing.vue");
            assert!(missing["diagnostics"][0]["detail"]
                .as_str()
                .unwrap()
                .contains("./missing.ts"));
        }
    }
}
