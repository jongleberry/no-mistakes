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
    let Err(platform_error) = std::fs::File::open(root.join("blocked.md")) else {
        return; // Privileged users bypass mode bits.
    };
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
    let normalized = serde_json::to_string_pretty(&checks)
        .unwrap()
        .replace(&platform_error.to_string(), "<read error>");
    insta::assert_snapshot!("selected_read_errors", normalized);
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

fn message_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/audit-unread/messages")
}

fn message_findings() -> Vec<serde_json::Value> {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(message_fixture())
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    report["rules"].as_array().unwrap().clone()
}

#[test]
fn selected_read_rules_apply_entry_messages_once() {
    let findings = message_findings();
    for (rule, target, prefix) in [
        (
            "doc-consistency",
            Some("required-substring:Install"),
            "Update docs",
        ),
        ("no-git-identity-mutation", None, "Keep identity"),
    ] {
        let finding = findings
            .iter()
            .find(|f| f["rule"] == rule && f["target"].as_str() == target)
            .unwrap();
        let message = finding["message"].as_str().unwrap();
        assert!(message.starts_with(prefix), "{message}");
        assert_eq!(message.matches(prefix).count(), 1, "{message}");
    }
}

#[test]
fn selected_read_rules_preserve_banned_pattern_message() {
    let findings = message_findings();
    let pattern = findings
        .iter()
        .find(|f| f["rule"] == "doc-consistency" && f.get("target").is_none())
        .unwrap();
    assert_eq!(pattern["message"], "Remove placeholder");
}

#[test]
#[should_panic(expected = "doc-consistency must be in SELF_PREFIXED_RULES")]
fn selected_read_rules_reject_unlisted_prefixing_callers() {
    use no_mistakes_core::codebase::rules::file_diagnostics::{application, InputUncertainty};
    let root = message_fixture();
    let config: no_mistakes::config::v2::NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap())
            .unwrap();
    let sources = source_store_for_files(&[]);
    application(
        &root,
        &sources,
        &config,
        &config.rules[0],
        vec![],
        true,
        InputUncertainty::Read,
    )
    .unwrap();
}
