use serde_json::Value;
use std::path::PathBuf;
use std::process::Output;

const RULE: &str = "test-no-live-repository-scan";

fn root() -> PathBuf {
    crate::check_json_snapshot::rules_path(RULE, "fixture", "")
}

fn check(config: &str) -> (Output, Value) {
    let root = root();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--format", "json", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join(config))
        .output()
        .unwrap();
    let report = serde_json::from_slice(&output.stdout).unwrap_or(Value::Null);
    (output, report)
}

fn located(items: &Value) -> Vec<String> {
    let mut found: Vec<String> = items
        .as_array()
        .map(|items| items.as_slice())
        .unwrap_or_default()
        .iter()
        .filter(|item| item["rule"] == RULE)
        .map(|item| format!("{}:{}", item["file"].as_str().unwrap(), item["line"]))
        .collect();
    found.sort();
    found
}

#[test]
fn default_policy_json_snapshot() {
    let root = root();
    let cases: Vec<(&str, PathBuf, PathBuf)> = [
        ("default", ".no-mistakes.yml"),
        ("unresolved_report", "report.yml"),
        ("custom_fixture_dirs", "fixture-dirs.yml"),
        ("glob_root", "glob-root.yml"),
        ("exclude_roots", "exclude-roots.yml"),
        ("import_only_file_root", "file-root.yml"),
        ("extra_enumerator", "enumerators.yml"),
        ("container_exports", "containers.yml"),
        ("severity_advisory", "advisory.yml"),
    ]
    .into_iter()
    .map(|(label, config)| (label, root.clone(), root.join(config)))
    .collect();
    crate::check_json_snapshot::assert_saved_fixture("test_no_live_repository_scan", &cases);
}

#[test]
fn rejects_scans_reachable_from_vitest_roots_and_allows_bounded_input() {
    let (output, report) = check(".no-mistakes.yml");
    assert_eq!(output.status.code(), Some(1), "{report}");
    let findings = located(&report["rules"]);
    for expected in [
        "tests/direct-module-scope.test.ts:7",
        "tests/aliased-call.test.ts:7",
        "tests/aliased-call.test.ts:8",
        "tests/aliased-call.test.ts:9",
        "tests/aliased-call.test.ts:10",
        "tests/aliased-call.test.ts:11",
        "tests/glob-package.test.ts:5",
        "tests/glob-package.test.ts:6",
        "helpers/workflows.ts:7",
        "helpers/policy-scan.ts:5",
        "helpers/scan-on-import.ts:3",
        "tests/path-edge.test.ts:19",
        "tests/path-forms.test.ts:13",
        "tests/path-forms.test.ts:14",
        "tests/path-forms.test.ts:15",
        "tests/path-forms.test.ts:16",
        "tests/path-forms.test.ts:17",
        "tests/path-forms.test.ts:21",
        "tests/path-forms.test.ts:28",
        "tests/path-forms.test.ts:29",
        "tests/require-mixed.test.ts:4",
        "tests/require-mixed.test.ts:5",
        "tests/require-mixed.test.ts:10",
        "tests/require-boundaries.test.ts:3",
        "tests/require-boundaries.test.ts:5",
        "tests/require-boundaries.test.ts:9",
        "tests/require-bindings.test.ts:7",
        "tests/require-bindings.test.ts:8",
        "tests/require-bindings.test.ts:9",
        "tests/require-forward.test.ts:3",
        "tests/require-provenance.test.ts:3",
        "tests/require-provenance.test.ts:6",
        "tests/require-provenance.test.ts:9",
        "tests/require-container.test.ts:10",
        "helpers/type-only-require.ts:4",
    ] {
        assert!(
            findings.contains(&expected.to_string()),
            "{expected}: {findings:?}"
        );
    }
    for allowed in [
        "helpers/list-files.ts",
        "bounded-fixtures",
        "owned-temp-root",
        "suppressed",
        "scripts/live-scan",
    ] {
        assert!(
            findings.iter().all(|f| !f.contains(allowed)),
            "{allowed}: {findings:?}"
        );
    }
    // Unresolved provenance is advisory by default, so it never passes silently.
    let advisories = located(&report["advisories"]);
    assert!(!advisories.contains(&"helpers/list-files.ts:4".to_string()));
    for expected in [
        "tests/path-forms.test.ts:23",
        "tests/path-forms.test.ts:27",
        "tests/path-edge.test.ts:11",
        "tests/path-edge.test.ts:22",
        "tests/require-computed-only.test.ts:3",
        "tests/require-container.test.ts:2",
        "tests/require-container.test.ts:6",
        "tests/require-mixed.test.ts:14",
        "tests/require-boundaries.test.ts:27",
        "tests/require-shadowed-load.test.ts:5",
        "tests/require-unmodeled-patterns.test.ts:4",
        "tests/require-unmodeled-patterns.test.ts:5",
        "tests/require-unmodeled-patterns.test.ts:6",
        "tests/require-unmodeled-patterns.test.ts:7",
        "tests/require-unmodeled-patterns.test.ts:8",
        "tests/require-before-init.test.ts:2",
        "tests/unresolved-receiver.test.ts:3",
        "tests/unresolved-root.test.ts:8",
    ] {
        assert!(
            advisories.contains(&expected.to_string()),
            "{expected}: {advisories:?}"
        );
    }
    // A CommonJS global and cwd-less glob options are live, not unresolved.
    assert!(findings.contains(&"tests/path-edge.test.ts:15".to_string()));
    assert!(findings.contains(&"tests/path-edge.test.ts:20".to_string()));
    // The plain binding's resolved scans have independent roots; its require
    // declaration does not also need an unresolved advisory.
    assert!(!advisories.contains(&"tests/require-mixed.test.ts:8".to_string()));
    for absent in [2, 11, 16, 23, 24] {
        assert!(!findings.contains(&format!("tests/require-boundaries.test.ts:{absent}")));
        assert!(
            !advisories.contains(&format!("tests/require-boundaries.test.ts:{absent}")),
            "duplicate or suppressed require: {advisories:?}"
        );
    }
    assert_eq!(
        advisories
            .iter()
            .filter(|entry| *entry == "tests/require-boundaries.test.ts:27")
            .count(),
        1,
        "direct require scan must have one advisory: {advisories:?}"
    );
    for bounded in [4, 7, 10] {
        let location = format!("tests/require-provenance.test.ts:{bounded}");
        assert!(!findings.contains(&location), "bounded scan: {findings:?}");
        assert!(
            !advisories.contains(&location),
            "bounded scan: {advisories:?}"
        );
    }
    // Unknown exports keep a load advisory without inventing a live call target.
    let numeric = "tests/require-unmodeled-patterns.test.ts:6".to_string();
    assert!(!findings.contains(&numeric) && advisories.contains(&numeric));
    for recognized in [2, 5, 8] {
        assert!(
            !advisories.contains(&format!("tests/require-provenance.test.ts:{recognized}")),
            "recognized binding should not produce a duplicate advisory: {advisories:?}"
        );
    }
    assert!(
        !findings.contains(&"tests/require-forward.test.ts:6".to_string()),
        "forward fixture root: {findings:?}"
    );
    assert!(
        !advisories.contains(&"tests/require-forward.test.ts:6".to_string()),
        "forward fixture root: {advisories:?}"
    );
    for list in [&findings, &advisories] {
        assert!(
            list.iter()
                .all(|item| !item.starts_with("tests/imported-require")),
            "imported factory is not a CommonJS load: {list:?}"
        );
        for line in [11, 12, 13] {
            assert!(!list.contains(&format!("tests/require-container.test.ts:{line}")));
        }
    }
}

#[test]
fn configured_children_keep_commonjs_containers_visible() {
    let (_, report) = check("containers.yml");
    // An explicit module-wide override also includes its normally pure helpers.
    assert!(located(&report["rules"]).contains(&"tests/require-container.test.ts:13".to_string()));
    let advisories = located(&report["advisories"]);
    for line in [2, 5] {
        let expected = format!("tests/require-custom-container.test.ts:{line}");
        assert!(advisories.contains(&expected), "{expected}: {advisories:?}");
    }
}

#[test]
fn unresolved_root_can_fail_the_run_and_severity_demotes_everything() {
    let (_, report) = check("report.yml");
    let findings = located(&report["rules"]);
    assert!(
        findings.contains(&"tests/unresolved-root.test.ts:8".to_string()),
        "{findings:?}"
    );
    assert!(!findings.contains(&"helpers/list-files.ts:4".to_string()));
    let (output, report) = check("advisory.yml");
    assert!(output.status.success(), "{report}");
    assert!(located(&report["rules"]).is_empty(), "{report}");
    assert!(located(&report["advisories"]).len() > 10, "{report}");
}

#[test]
fn documented_options_narrow_and_extend_the_policy() {
    let (_, report) = check("fixture-dirs.yml");
    let findings = located(&report["rules"]);
    // `fixtureDirs` replaces the defaults, so the old fixtures directory is live.
    assert!(
        findings.contains(&"tests/bounded-fixtures.test.ts:7".to_string()),
        "{findings:?}"
    );
    let (_, report) = check("glob-root.yml");
    let findings = located(&report["rules"]);
    assert_eq!(findings, ["helpers/policy-scan.ts:5"], "{findings:?}");
    // A root with no call site of its own still reaches its imports' module scope.
    let (_, report) = check("file-root.yml");
    assert_eq!(
        located(&report["rules"]),
        ["helpers/scan-on-import.ts:3"],
        "{report}"
    );
    let (_, report) = check("enumerators.yml");
    let findings = located(&report["rules"]);
    assert!(
        findings.contains(&"tests/extra-enumerator.test.ts:4".to_string()),
        "{findings:?}"
    );
    let (_, report) = check(".no-mistakes.yml");
    assert!(!located(&report["rules"]).contains(&"tests/extra-enumerator.test.ts:4".to_string()));
}

#[test]
fn invalid_options_are_configuration_errors() {
    let (output, _) = check("invalid.yml");
    let text = String::from_utf8_lossy(&output.stderr).to_string()
        + &String::from_utf8_lossy(&output.stdout);
    assert!(!output.status.success());
    assert!(
        text.contains("fixtureDirs must list path segments"),
        "{text}"
    );
}

#[test]
fn import_meta_main_reachability_check_json_snapshot() {
    let root = crate::check_json_snapshot::rules_path(RULE, "main-guards", "");
    let cases: Vec<_> = [
        ("guarded_import", ".no-mistakes.yml"),
        ("reachable_controls", "controls.yml"),
        ("direct_call", "direct.yml"),
        ("forbidden_explicit_file", "forbidden-file.yml"),
        ("forbidden_explicit_glob", "forbidden-glob.yml"),
    ]
    .into_iter()
    .map(|(label, config)| (label, root.clone(), root.join(config)))
    .collect();
    crate::check_json_snapshot::assert_saved_fixture(
        "test_no_live_repository_scan_main_guards",
        &cases,
    );
}

#[test]
fn shadowed_workspace_entries_are_visible_only_to_runtime_test_rules() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/codebase-analysis/thistle-runtime")
        .canonicalize()
        .unwrap();
    let cases = [("thistle", root.clone(), root.join(".no-mistakes.yml"))];
    for (rule, name, target) in [
        (RULE, "thistle_scan", "live repository scan"),
        (
            "test-no-unmocked-dynamic-imports",
            "thistle_dynamic",
            "packages/sprig/pollen.js",
        ),
        (
            "required-entrypoint-reachability",
            "thistle_entry",
            "garden.test.js",
        ),
    ] {
        let mut args = vec!["--only", rule];
        for snapshot in [name.to_owned(), format!("{name}_combined")] {
            let result = crate::check_json_snapshot::assert_saved_fixture_report(
                &snapshot,
                &cases,
                &[],
                &args,
            );
            let rows = &result["thistle"]["report"]["rules"];
            assert_eq!(rows.as_array().unwrap().len(), 1, "{result}");
            assert_eq!(rows[0]["rule"], rule);
            assert_eq!(rows[0]["file"], "packages/sprig/index.js");
            assert_eq!(rows[0]["target"], target);
            args.extend(["--only", "forbidden-dependencies"]);
        }
    }
}

#[test]
fn shadowed_workspace_entries_respect_runner_aliases_and_required_sources() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/codebase-analysis")
        .canonicalize()
        .unwrap();
    let shared = [
        "vitest",
        "duplicate",
        "unknown",
        "overlap",
        "test-alias",
        "merge",
        "inherited",
        "independent",
        "require",
        "getter",
        "policy",
        "replace",
        "fallback",
        "spread",
        "source-mock",
        "mutated",
        "uncertain",
        "test-helper",
        "test-unknown",
    ];
    for (name, rule, extra) in [
        (
            "thistle_runner_dynamic",
            "test-no-unmocked-dynamic-imports",
            &["jest", "jest-unknown", "direct", "registration"][..],
        ),
        (
            "thistle_runner_scan",
            RULE,
            &["broken", "mocked", "setup", "config"][..],
        ),
    ] {
        let projects = shared.iter().chain(extra);
        let duplicate = fixtures.join("thistle-runtime-duplicate");
        let cases = projects
            .map(|&project| {
                let root = fixtures.join(format!("thistle-runtime-{project}"));
                (project, root.clone(), root.join(".no-mistakes.yml"))
            })
            .chain([("active", duplicate.clone(), duplicate.join("active.yml"))])
            .collect::<Vec<_>>();
        let result = crate::check_json_snapshot::assert_saved_fixture_report(
            name,
            &cases,
            &[],
            &["--only", rule],
        );
        assert_eq!(result["duplicate"]["exitCode"], 0, "{result}");
        assert_eq!(result["vitest"]["exitCode"], 0, "{result}");
        assert_eq!(result["test-alias"]["exitCode"], 0, "{result}");
        for case in ["mutated", "uncertain", "test-helper", "spread"] {
            let rows = result[case]["report"]["rules"].as_array().unwrap();
            assert_eq!(rows.len(), 1, "{result}");
            assert_eq!(rows[0]["target"], "unanalyzable", "{result}");
        }
        assert_eq!(
            result["uncertain"]["report"]["rules"][0]["file"],
            "helper.ts"
        );
        assert_eq!(result["policy"]["exitCode"], 0, "{result}");
        assert_eq!(result["fallback"]["exitCode"], 0, "{result}");
        assert_eq!(result["inherited"]["exitCode"], 0, "{result}");
        for case in ["active", "independent", "require", "source-mock", "replace"] {
            assert_eq!(
                result[case]["report"]["rules"][0]["file"], "packages/sprig/index.js",
                "{result}"
            );
        }
        assert_eq!(
            result["getter"]["report"]["rules"][0]["target"], "unanalyzable",
            "{result}"
        );
        assert_eq!(result["merge"]["exitCode"], 0, "{result}");
        assert_eq!(
            result["test-unknown"]["report"]["rules"][0]["target"], "unanalyzable",
            "{result}"
        );
        if rule == RULE {
            assert_eq!(
                result["overlap"]["report"]["rules"][0]["file"],
                "packages/sprig/index.js"
            );
            assert_eq!(result["mocked"]["exitCode"], 0, "{result}");
            for root in ["setup", "config"] {
                assert!(
                    result[root]["report"]["incomplete"][0]["file"]
                        .as_str()
                        .unwrap()
                        .ends_with("packages/sprig/pollen.js"),
                    "{result}"
                );
            }
            assert_eq!(result["broken"]["exitCode"], 1, "{result}");
            assert!(result["broken"]["report"]["incomplete"][0]["file"]
                .as_str()
                .unwrap()
                .ends_with("packages/sprig/index.js"));
        } else {
            assert_eq!(
                result["jest-unknown"]["report"]["rules"][0]["target"],
                "unanalyzable"
            );
            let targets = result["direct"]["report"]["rules"]
                .as_array()
                .unwrap()
                .iter()
                .map(|row| row["target"].as_str().unwrap())
                .collect::<Vec<_>>();
            assert_eq!(
                targets,
                ["packages/sprig/index.js", "packages/sprig/pollen.js"]
            );
            assert_eq!(result["jest"]["exitCode"], 0, "{result}");
            for case in ["overlap", "registration"] {
                assert_eq!(result[case]["exitCode"], 0, "{result}");
            }
        }
        let report = &result["unknown"]["report"];
        let rows = report["advisories"]
            .as_array()
            .unwrap()
            .iter()
            .chain(report["rules"].as_array().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(rows.len(), 1, "{result}");
        assert_eq!(rows[0]["target"], "unanalyzable");
    }
}

#[test]
fn shadowed_workspace_entries_use_the_selected_project_and_helper_mocks() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/codebase-analysis")
        .canonicalize()
        .unwrap();
    let cases = ["extension", "projects", "helper"].map(|name| {
        let root = fixtures.join(format!("thistle-runtime-{name}"));
        (name, root.clone(), root.join(".no-mistakes.yml"))
    });
    for (rule, snapshot) in [
        (RULE, "thistle_project_scan"),
        (
            "test-no-unmocked-dynamic-imports",
            "thistle_project_dynamic",
        ),
    ] {
        let results = crate::check_json_snapshot::assert_saved_fixture_report(
            snapshot,
            &cases,
            &[],
            &["--only", rule],
        );
        assert_eq!(
            results["extension"]["report"]["rules"][0]["file"], "packages/sprig/index.js",
            "{results}"
        );
        assert_eq!(results["projects"]["exitCode"], 0, "{results}");
        assert_eq!(results["helper"]["exitCode"], 0, "{results}");
    }
}

#[path = "cli_check_rules_test_no_live_repository_scan_callers.rs"]
mod runtime_callers;
#[path = "cli_check_rules_test_no_live_repository_scan_calls.rs"]
mod runtime_calls;
