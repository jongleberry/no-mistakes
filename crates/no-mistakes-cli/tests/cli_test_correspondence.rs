use crate::check_json_case::case;
use crate::check_json_snapshot::assert_saved_fixture_report;

#[test]
fn test_correspondence_check_json_snapshot() {
    let report = assert_saved_fixture_report(
        "test_correspondence",
        &[case(
            "layouts",
            "test-cases/rules/test-correspondence/fixture",
            ".no-mistakes.yml",
        )],
        &[],
        &[],
    );
    assert_eq!(report["layouts"]["exitCode"], 1, "{report}");
    let findings = report["layouts"]["report"]["rules"].as_array().unwrap();
    for file in [
        "rust/app/src/broken.rs",
        "rust/app/src/block_scope.rs",
        "rust/inferred-helper/tests/smoke.rs",
        "rust/lexical-shadow/src/lib.rs",
        "rust/app/src/inline_self.rs",
        "rust/shadow/src/lib.rs",
        "rust/app/src/double_super_tests.rs",
        "rust/app/src/nested_wrong_tests.rs",
        "rust/app/src/opaque_macros.rs",
        "rust/cfg-alias/src/lib.rs",
        "rust/generic-shadow/src/lib.rs",
        "rust/lexical-module/src/lib.rs",
        "rust/lexical-type/src/lib.rs",
        "rust/app/src/orphan_tests.rs",
        "rust/app/src/wrong_tests.rs",
        "rust/app/tests/foreign.rs",
        "rust/app/tests/helper_only.rs",
        "rust/app/tests/scenario.rs",
        "rust/custom/spec/integration/wrong.rs",
        "rust/external-targets/ambiguous-left/tests/public_api.rs",
        "ts/app/src/foreign.test.ts",
        "ts/app/src/orphan.test.ts",
        "ts/app/src/wrong.test.ts",
    ] {
        assert!(
            findings.iter().any(|finding| finding["file"] == file),
            "{file}: {report}"
        );
    }
    for file in [
        "custom/specifications/spec-grid.edge.mjs",
        "rust/app/src/child/tests.rs",
        "rust/app/src/directory_widget/tests/mod.rs",
        "rust/app/src/implementation_tests.rs",
        "rust/external-targets/app/tests/public_api.rs",
        "rust/external-targets/app/tests/api.rs",
        "rust/external-targets/internal-path/tests/public_api.rs",
        "rust/external-targets/shared/library.rs",
        "rust/external-targets/shared/api.rs",
        "rust/external-targets/shared/ambiguous_api.rs",
        "rust/inferred-helper/support/helpers.rs",
        "markers/tests/unit/value.test.ts",
        "rust/legacy-fallback/src/main.rs",
        "rust/legacy-fallback/src/bench.rs",
        "rust/legacy-library/src/legacy_api.rs",
        "rust/lexical-imports/src/lib.rs",
        "rust/target-edition/src/main.rs",
        "rust/no-autolib/src/lib.rs",
        "rust/no-autolib/src/lib/tests.rs",
        "rust/no-autolib/src/main.rs",
        "rust/app/src/inline.rs",
        "rust/app/src/inline_qualified.rs",
        "rust/app/src/lib_tests.rs",
        "rust/app/src/inline_struct.rs",
        "rust/app/src/inline_matches.rs",
        "rust/app/src/inline_matches_guard.rs",
        "rust/app/src/alias.rs",
        "rust/app/src/inline_override/inline_override_tests.rs",
        "narrow/source.test.ts",
        "ts/app/src/lazy.test.tsx",
        "ts/app/src/shape.test.ts",
        "rust/app/src/widget_tests.rs",
        "rust/binary/src/bin/worker/tests.rs",
        "rust/binary/examples/demo_tests.rs",
        "rust/binary/benches/timed/tests.rs",
        "rust/binary/src/lib.rs",
        "rust/binary/src/tests.rs",
        "rust/app/src/scenario/boundary_tests.rs",
        "rust/app/src/sibling_tests.rs",
        "rust/app/tests/public_api.rs",
        "rust/app/tests/common/mod.rs",
        "rust/custom/source/engine.rs",
        "rust/custom/source/engine_tests.rs",
        "rust/custom/spec/integration/smoke.rs",
        "rust/shadow/tests/absolute.rs",
        "ts/app/__tests__/helpers.ts",
        "ts/app/__tests__/panel.unit.test.ts",
        "ts/app/src/button.test.ts",
        "ts/app/src/input.spec.ts",
        "ts/app/src/suppressed.test.ts",
    ] {
        assert!(
            findings.iter().all(|finding| finding["file"] != file),
            "{file}: {report}"
        );
    }
}

#[test]
fn test_correspondence_rust_production_directory_check_json_snapshot() {
    let root = "test-cases/rules/test-correspondence/rust-production-tests-dir";
    let report = assert_saved_fixture_report(
        "test_correspondence_rust_production_directory",
        &[
            case("default", root, ".no-mistakes.yml"),
            case("source-to-test", root, "source-to-test.yml"),
            case("configured", root, "configured.yml"),
            case("file-cfg", root, "file-cfg.yml"),
        ],
        &[],
        &[],
    );
    assert_eq!(report["default"]["exitCode"], 0, "{report}");
    for case in ["source-to-test", "configured", "file-cfg"] {
        assert_eq!(report[case]["exitCode"], 1, "{report}");
    }
}

#[test]
fn test_correspondence_rust_unknown_ancestry_check_json_snapshot() {
    let report = assert_saved_fixture_report(
        "test_correspondence_rust_unknown_ancestry",
        &[case(
            "included-declaration",
            "test-cases/rules/test-correspondence/rust-test-ancestry",
            ".no-mistakes.yml",
        )],
        &[],
        &[],
    );
    assert_eq!(report["included-declaration"]["exitCode"], 1, "{report}");
}

#[test]
fn test_correspondence_reports_invalid_options_and_unresolved_subjects() {
    let root = "test-cases/rules/test-correspondence/contracts";
    let report = assert_saved_fixture_report(
        "test_correspondence_contracts",
        &[
            case("analysis", root, ".no-mistakes.yml"),
            case("invalid-pattern", root, "invalid-pattern.yml"),
            case("invalid-directory", root, "invalid-directory.yml"),
            case("missing-roots", root, "missing-roots.yml"),
        ],
        &[],
        &[],
    );
    assert_eq!(report["invalid-pattern"]["exitCode"], 2, "{report}");
    assert_eq!(report["invalid-directory"]["exitCode"], 2, "{report}");
    assert_eq!(report["missing-roots"]["exitCode"], 1, "{report}");
    let incomplete = report["missing-roots"]["report"]["incomplete"].to_string();
    for key in [
        "tests.python.packages",
        "tests.go.modules",
        "tests.rails.apps",
        "tests.php.apps",
        "tests.java.packages",
        "tests.kotlin.packages",
        "tests.elixir.apps",
        "tests.dart.packages",
        "tests.swift.packages",
        "tests.dotnet.solutions or tests.dotnet.projects",
    ] {
        assert!(incomplete.contains(key), "{key}: {report}");
    }
    for language in [
        "python", "go", "ruby", "php", "java", "kotlin", "elixir", "dart", "swift", "csharp",
    ] {
        assert!(
            incomplete.contains(&format!("language `{language}`")),
            "{language}: {report}"
        );
    }
    let analysis = &report["analysis"];
    assert_eq!(analysis["exitCode"], 1, "{analysis}");
    let findings = analysis["report"]["rules"].as_array().unwrap();
    let files: std::collections::BTreeSet<_> = findings
        .iter()
        .filter_map(|finding| finding["file"].as_str())
        .collect();
    assert_eq!(
        files,
        std::collections::BTreeSet::from([
            "rust/app/integration/missing.rs",
            "rust/app/spec/only_helper.rs",
            "rust/app/spec/shared_helper.rs",
            "rust/app/src/compound_invalid.rs",
            "rust/app/src/feature_api_tests.rs",
            "rust/conflicting-layout/integration/ambiguous_subject.rs",
            "rust/cyclic-layout/integration/cyclic_target.rs",
            "rust/invalid/Cargo.toml",
            "rust/missing-target/integration/missing_subject.rs",
            "rust/shared-module/src/shared.rs",
            "ts/ready.test.ts",
        ]),
        "{analysis}",
    );
}

#[path = "cli_test_correspondence_frontends.rs"]
mod frontends;

#[test]
fn test_correspondence_go_expected_sources_stay_in_the_package_directory() {
    let report = assert_saved_fixture_report(
        "test_correspondence_go_boundary",
        &[case(
            "go-boundary",
            "test-cases/rules/test-correspondence/go-boundary",
            ".no-mistakes.yml",
        )],
        &[],
        &[],
    );
    let result = &report["go-boundary"];
    assert_eq!(result["exitCode"], 1, "{result}");
    let files: std::collections::BTreeSet<_> = result["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|finding| finding["file"].as_str())
        .collect();
    assert_eq!(
        files,
        std::collections::BTreeSet::from(["app/tests/widget_test.go", "app/widget.go"]),
        "{result}"
    );
}

#[test]
fn test_correspondence_python_source_root_wins_over_an_indexed_root_module() {
    let report = assert_saved_fixture_report(
        "test_correspondence_python_source_root",
        &[case(
            "python-source-root",
            "test-cases/rules/test-correspondence/python-source-root",
            ".no-mistakes.yml",
        )],
        &[],
        &[],
    );
    let result = &report["python-source-root"];
    assert_eq!(result["exitCode"], 0, "{result}");
}

#[test]
fn test_correspondence_baseline_reports_new_findings() {
    let root = "test-cases/rules/test-correspondence/baseline";
    let report = assert_saved_fixture_report(
        "test_correspondence_baseline",
        &[
            case("baseline", root, ".no-mistakes.yml"),
            case("overlap", root, "overlapping.yml"),
            case("stale", root, "stale.yml"),
            case("compact", root, "compact.yml"),
            case("invalid-path", root, "invalid-baseline-path.yml"),
        ],
        &[],
        &[],
    );
    let result = &report["baseline"];
    assert_eq!(result["exitCode"], 1, "{result}");
    let findings = result["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{result}");
    assert_eq!(findings[0]["file"], "new.spec.ts", "{result}");
    let overlapping = &report["overlap"];
    assert_eq!(overlapping["exitCode"], 1, "{overlapping}");
    let findings = overlapping["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{overlapping}");
    assert_eq!(findings[0]["file"], "existing.test.ts", "{overlapping}");
    let stale = &report["stale"];
    assert_eq!(stale["exitCode"], 0, "{stale}");
    assert!(
        stale["report"]["rules"].as_array().unwrap().is_empty(),
        "{stale}"
    );
    let advisories = stale["report"]["advisories"].as_array().unwrap();
    assert_eq!(advisories.len(), 2, "{stale}");
    for advisory in advisories {
        assert_eq!(advisory["rule"], "unused-allow-entry", "{stale}");
        assert_eq!(advisory["file"], "stale.json", "{stale}");
    }
    let mut lines: Vec<_> = advisories
        .iter()
        .map(|advisory| advisory["line"].as_u64().unwrap())
        .collect();
    lines.sort_unstable();
    assert_eq!(lines, [7, 12], "{stale}");
    let compact = &report["compact"]["report"]["advisories"];
    assert_eq!(compact.as_array().unwrap().len(), 1, "{compact}");
    assert_eq!(compact[0]["line"], 1, "{compact}");
    let invalid = &report["invalid-path"];
    assert_eq!(invalid["exitCode"], 2, "{invalid}");
    assert!(
        invalid["stderr"]
            .as_str()
            .unwrap()
            .contains("baselineFile must be a nonempty path relative to the analysis root"),
        "{invalid}"
    );
}

#[test]
fn test_correspondence_baseline_audits_only_analyzable_files() {
    let report = assert_saved_fixture_report(
        "test_correspondence_baseline_audit",
        &[case(
            "audit",
            "test-cases/rules/test-correspondence/baseline-audit",
            ".no-mistakes.yml",
        )],
        &[],
        &[],
    );
    let result = &report["audit"];
    let advisories = result["report"]["advisories"].as_array().unwrap();
    let targets: std::collections::BTreeSet<_> = advisories
        .iter()
        .filter(|finding| finding["rule"] == "unused-allow-entry")
        .map(|finding| finding["target"].as_str().unwrap())
        .collect();
    assert_eq!(
        targets,
        std::collections::BTreeSet::from(["ts/deleted.test.ts", "ts/stale.test.ts"]),
        "{result}"
    );
    let findings = result["report"]["rules"].as_array().unwrap();
    for file in [
        "rust/bad/Cargo.toml",
        "rust/good/partial/Cargo.toml",
        "rust/good/tests/broken.rs",
    ] {
        assert!(
            findings
                .iter()
                .any(|finding| finding["file"] == file && finding["target"] == "unanalyzable"),
            "{result}"
        );
    }
}

#[test]
fn test_correspondence_baseline_respects_enabled_checks_and_repaired_manifests() {
    let filter_root = "test-cases/rules/test-correspondence/baseline-filter";
    let subject_root = "test-cases/rules/test-correspondence/baseline-subject-coverage";
    let report = assert_saved_fixture_report(
        "test_correspondence_baseline_filtered",
        &[
            case("filtered", filter_root, ".no-mistakes.yml"),
            case("overlap", filter_root, "overlap.yml"),
            case("location-only", subject_root, "location.yml"),
            case("subject-enabled", subject_root, "subject.yml"),
            case("subject-parse-overlap", subject_root, "overlap.yml"),
            case("subject-parse-combined", subject_root, "combined.yml"),
            case(
                "external-owner",
                "test-cases/rules/test-correspondence/baseline-external-owner",
                ".no-mistakes.yml",
            ),
        ],
        &[],
        &[],
    );
    for case in ["filtered", "overlap"] {
        let result = &report[case];
        let mut lines: Vec<_> = result["report"]["advisories"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|finding| finding["rule"] == "unused-allow-entry")
            .map(|finding| finding["line"].as_u64().unwrap())
            .collect();
        lines.sort_unstable();
        let expected: &[u64] = if case == "filtered" {
            &[2, 17, 22, 32]
        } else {
            &[2, 17, 22, 27, 32]
        };
        assert_eq!(lines, expected, "{result}");
    }
    let external = &report["external-owner"]["report"]["advisories"];
    assert_eq!(external.as_array().unwrap().len(), 1, "{external}");
    assert_eq!(external[0]["target"], "crate/Cargo.toml", "{external}");
    let location = &report["location-only"]["report"]["advisories"];
    assert!(location.as_array().unwrap().is_empty(), "{location}");
    let subject = &report["subject-enabled"]["report"]["advisories"];
    assert_eq!(subject.as_array().unwrap().len(), 1, "{subject}");
    assert_eq!(subject[0]["target"], "widget.test.ts", "{subject}");
    for key in ["subject-parse-overlap", "subject-parse-combined"] {
        let parse_failure = &report[key]["report"];
        let advisories = parse_failure["advisories"].as_array().unwrap();
        assert_eq!(advisories.len(), 1, "{parse_failure}");
        assert_eq!(advisories[0]["line"], 2, "{parse_failure}");
        let findings = &parse_failure["rules"];
        assert_eq!(findings[0]["target"], "unanalyzable", "{parse_failure}");
    }
}

#[test]
fn test_correspondence_baseline_locates_each_row_in_mixed_json() {
    let root = "test-cases/rules/test-correspondence/baseline";
    let report = assert_saved_fixture_report(
        "test_correspondence_baseline_mixed_lines",
        &[
            case("mixed", root, "mixed-lines.yml"),
            case("invalid", root, "invalid-row.yml"),
            case("missing-file", root, "missing-file.yml"),
            case("invalid-document", root, "invalid-document.yml"),
        ],
        &[],
        &[],
    );
    let result = &report["mixed"];
    let lines: std::collections::BTreeMap<_, _> = result["report"]["advisories"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["rule"] == "unused-allow-entry")
        .map(|finding| {
            (
                finding["target"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        lines,
        std::collections::BTreeMap::from([
            ("gone1.ts", 2),
            ("gone2.ts", 2),
            ("gone3.ts", 3),
            ("gone4.ts", 4),
        ]),
        "{result}"
    );
    for (key, expected) in [
        ("invalid", "row starts at line 3"),
        ("missing-file", "read test correspondence baseline"),
        ("invalid-document", "parse test correspondence baseline"),
    ] {
        let invalid = &report[key];
        assert_eq!(invalid["exitCode"], 1, "{invalid}");
        let message = &invalid["report"]["incomplete"][0]["message"];
        assert!(message.as_str().unwrap().contains(expected), "{invalid}");
    }
}

#[test]
fn test_correspondence_versioned_baseline_survives_reworded_messages() {
    let root = "test-cases/rules/test-correspondence/baseline-reworded";
    let report = assert_saved_fixture_report(
        "test_correspondence_baseline_reworded",
        &[
            case("reworded", root, ".no-mistakes.yml"),
            case("legacy-reworded", root, "legacy-reworded.yml"),
            case("with-new", root, "with-new.yml"),
            case("stale", root, "stale.yml"),
            case("invalid-version", root, "invalid-version.yml"),
            case("invalid-entry", root, "invalid-entry.yml"),
        ],
        &[],
        &[],
    );
    assert_eq!(report["reworded"]["exitCode"], 0, "{report}");
    assert!(report["reworded"]["report"]["rules"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(report["reworded"]["report"]["advisories"]
        .as_array()
        .unwrap()
        .is_empty());
    // A legacy message-keyed row stops matching once the message is reworded.
    assert_eq!(report["legacy-reworded"]["exitCode"], 1, "{report}");
    let legacy = &report["legacy-reworded"]["report"];
    assert_eq!(legacy["rules"].as_array().unwrap().len(), 1, "{report}");
    assert_eq!(
        legacy["advisories"][0]["rule"], "unused-allow-entry",
        "{report}"
    );
    assert_eq!(report["with-new"]["exitCode"], 1, "{report}");
    let new_findings = report["with-new"]["report"]["rules"].as_array().unwrap();
    assert_eq!(new_findings.len(), 1, "{report}");
    assert_eq!(new_findings[0]["file"], "new.spec.ts", "{report}");
    assert_eq!(report["stale"]["exitCode"], 0, "{report}");
    let mut stale_lines: Vec<_> = report["stale"]["report"]["advisories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|advisory| advisory["line"].as_u64().unwrap())
        .collect();
    stale_lines.sort_unstable();
    assert_eq!(stale_lines, [8, 13], "{report}");
    for (key, expected) in [
        ("invalid-version", "unsupported baseline version 2"),
        ("invalid-entry", "row starts at line 4"),
    ] {
        assert_eq!(report[key]["exitCode"], 1, "{report}");
        let message = report[key]["report"]["incomplete"][0]["message"]
            .as_str()
            .unwrap();
        assert!(message.contains(expected), "{key}: {report}");
    }
}
