use no_mistakes::check_runner::{run_all_with_options, AnalysisOptions};
use no_mistakes::codebase::analysis_session::AnalysisSession;
use no_mistakes::codebase::check_facts::CheckFactMap;
use no_mistakes::codebase::rules::disable_directive_audit::PreparedDisableDirectives;
use no_mistakes::codebase::rules::source_store_for_files;
use std::path::PathBuf;

use super::saved_fixture;

#[cfg(unix)]
#[test]
fn cli_and_node_check_report_unreadable_selected_files_through_unanalyzable() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/unreadable-selected-files/fixture");
    let materialized = saved_fixture::materialize_path(&fixture);
    let root = materialized.path().canonicalize().unwrap();
    for args in [
        &["-c", "core.excludesFile=/dev/null", "init", "--quiet"][..],
        &[
            "-c",
            "core.excludesFile=/dev/null",
            "add",
            "--force",
            "--",
            ".",
        ],
    ] {
        let output = std::process::Command::new("git")
            .current_dir(&root)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let swapped = [
        "tests/sha/token.test.ts",
        "tests/integration/orders.test.ts",
        ".github/workflows/ci.yml",
        "Sources/PrintLogger.swift",
        "Sources/PrintAllowed.swift",
        "Sources/FeedViewModel.swift",
        "Sources/AllowedViewModel.swift",
        "notes/unselected.txt",
    ];
    for rel in swapped {
        let path = root.join(rel);
        std::fs::remove_file(&path).unwrap();
        std::os::unix::fs::symlink("missing-target", &path).unwrap();
    }

    let expected_pairs = [
        (
            "integration-test-no-mocks",
            "tests/integration/orders.test.ts",
        ),
        ("no-sparse-checkout", ".github/workflows/ci.yml"),
        ("no-test-git-sha", "tests/sha/token.test.ts"),
        ("swift-no-raw-print", "Sources/PrintLogger.swift"),
        ("swift-viewmodel-main-actor", "Sources/FeedViewModel.swift"),
    ];

    for (config_name, expected_exit, expected_rules, expected_advisories) in [
        (".no-mistakes.yml", 1, 5, 0),
        ("advise.yml", 0, 0, 5),
        ("ignore.yml", 0, 0, 0),
    ] {
        let config_path = root.join(config_name);
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["check", "--root"])
            .arg(&root)
            .arg("--config")
            .arg(&config_path)
            .args(["--format", "json"])
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(expected_exit),
            "{config_name}: stderr={}",
            String::from_utf8_lossy(&output.stderr)
        );
        let cli_json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let node_results = run_all_with_options(
            root.clone(),
            Some(config_path),
            None,
            false,
            false,
            AnalysisOptions::default(),
        )
        .unwrap();
        let node_json = no_mistakes::check_runner::results::json_value(&node_results);
        assert_eq!(
            cli_json["rules"], node_json["rules"],
            "{config_name}: CLI and Node rules differ"
        );
        assert_eq!(
            cli_json["advisories"], node_json["advisories"],
            "{config_name}: CLI and Node advisories differ"
        );
        let rules = cli_json["rules"].as_array().unwrap();
        let advisories = cli_json["advisories"].as_array().unwrap();
        assert_eq!(rules.len(), expected_rules, "{config_name}: {cli_json}");
        assert_eq!(
            advisories.len(),
            expected_advisories,
            "{config_name}: {cli_json}"
        );
        let items = if expected_rules > 0 {
            rules
        } else {
            advisories
        };
        if expected_rules > 0 || expected_advisories > 0 {
            let mut actual_pairs: Vec<_> = items
                .iter()
                .map(|item| {
                    assert_eq!(item["target"], "unanalyzable", "{item}");
                    assert!(
                        item["message"]
                            .as_str()
                            .unwrap()
                            .contains("cannot read source"),
                        "{item}"
                    );
                    (
                        item["rule"].as_str().unwrap(),
                        item["file"].as_str().unwrap(),
                    )
                })
                .collect();
            actual_pairs.sort_unstable();
            assert_eq!(actual_pairs, expected_pairs, "{config_name}");
        }
    }
}

#[test]
fn recorded_file_gap_suppresses_unused_disable_directive() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/no-sparse-checkout/fixture/fail")
        .canonicalize()
        .unwrap();
    let path = root.join(".github/workflows/disabled.yml");
    let config: no_mistakes::config::v2::NoMistakesConfig = serde_yaml::from_str(
        "reportUnusedDisableDirectives: report\nrules:\n  - rule: no-sparse-checkout\n    scope: repository\n    options: { unanalyzable: advise }\n",
    )
    .unwrap();
    let files = vec![path.clone()];
    let sources = source_store_for_files(&files);
    let prepared = PreparedDisableDirectives::prepare(&root, &config, &files, &sources).unwrap();
    let facts = CheckFactMap::default();

    let without_gap = AnalysisSession::disabled();
    let unused = prepared
        .findings_with_postgres(&config, &files, &sources, &facts, &[], &without_gap)
        .unwrap()
        .findings;
    assert_eq!(unused.len(), 1, "{unused:?}");
    assert_eq!(unused[0].rule, "unused-disable-directive");

    let with_gap = AnalysisSession::disabled();
    with_gap.record_check_file_analysis_gap("no-sparse-checkout", &path);
    let suppressed = prepared
        .findings_with_postgres(&config, &files, &sources, &facts, &[], &with_gap)
        .unwrap()
        .findings;
    assert!(suppressed.is_empty(), "{suppressed:?}");
}

#[cfg(unix)]
#[test]
fn selected_read_errors_reach_checks_traversal_and_queues() {
    use std::os::unix::fs::PermissionsExt;
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/audit-unread/fixture");
    let copy = saved_fixture::materialize_path(&fixture);
    let root = copy.path();
    for file in [
        "blocked.sh",
        "blocked.md",
        "blocked.yml",
        "sgconfig.yml",
        "notes.md",
        "blocked.ts",
        "Blocked.cs",
    ] {
        std::fs::set_permissions(root.join(file), std::fs::Permissions::from_mode(0o000)).unwrap();
    }
    if std::fs::File::open(root.join("blocked.md")).is_ok() {
        return; // Privileged users bypass mode bits.
    }
    let query = |args: &[&str]| {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(args)
            .arg("--root")
            .arg(root)
            .args(["--format", "json"])
            .output()
            .unwrap();
        let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        (
            output.status.code(),
            value,
            String::from_utf8(output.stderr).unwrap(),
        )
    };
    let (exit, checks, _) = query(&["check"]);
    assert_eq!(exit, Some(1), "{checks}");
    let findings = checks["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 3, "{checks}");
    assert_eq!(checks["advisories"].as_array().unwrap().len(), 2);
    assert_eq!(checks["advisories"][0]["rule"], "config-path-references");
    assert_eq!(checks["advisories"][0]["target"], "unanalyzable");
    for rule in ["doc-consistency", "no-git-identity-mutation"] {
        assert!(
            findings
                .iter()
                .any(|f| f["rule"] == rule && f["target"] == "unanalyzable"),
            "{checks}"
        );
    }
    let (exit, report, _) = query(&["dependencies", "App.cs"]);
    assert_eq!(exit, Some(0));
    assert!(
        report["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["kind"] == "unreadable-source" && d["file"] == "Blocked.cs"),
        "{report}"
    );
    let (exit, queues, warnings) = query(&["queues", "check"]);
    assert_eq!(exit, Some(0));
    assert_eq!(queues, serde_json::json!([]));
    assert!(warnings.contains("warning: blocked.ts:1"), "{warnings}");
    assert!(!warnings.contains("excluded.ts"), "{warnings}");
}
