use crate::check_json_case::case;
use crate::check_json_snapshot::assert_saved_fixture_report;

const FRONTEND_FIXTURE: &str = "test-cases/rules/test-correspondence/frontends";
const FRONTEND_PROFILES: [(&str, &str); 3] = [
    ("frontends", ".no-mistakes.yml"),
    ("go", "go.yml"),
    ("kotlin", "kotlin.yml"),
];

#[test]
fn test_correspondence_frontend_profiles_stay_within_extraction_budget() {
    for (label, config) in FRONTEND_PROFILES {
        let (_, root, config) = case(label, FRONTEND_FIXTURE, config);
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .current_dir(&root)
            .env(
                "CARGO_BIN_EXE_no-mistakes",
                env!("CARGO_BIN_EXE_no-mistakes"),
            )
            .args([
                "--lock-timeout",
                "0",
                "--jobs",
                "1",
                "--verbose-timings",
                "check",
                "--root",
            ])
            .arg(&root)
            .arg("--config")
            .arg(&config)
            .args(["--format", "json"])
            .output()
            .expect("run the frontend profile");
        let timings = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{label}: {timings}");
        let extractions: usize = timings
            .lines()
            .find_map(|line| line.strip_prefix("[work] lang_frontends.file_extractions: "))
            .unwrap_or_else(|| panic!("{label}: missing file extraction counter\n{timings}"))
            .parse()
            .expect("numeric file extraction count");
        assert!(
            extractions <= 60,
            "{label}: {extractions} file extractions exceeds budget of 60"
        );
    }
}

#[test]
fn test_correspondence_frontend_profiles_match_snapshot() {
    let mut cases = FRONTEND_PROFILES
        .map(|(label, config)| case(label, FRONTEND_FIXTURE, config))
        .to_vec();
    cases.extend([
        case("dotnet-projects", FRONTEND_FIXTURE, "dotnet-projects.yml"),
        case("dotnet-mixed", FRONTEND_FIXTURE, "dotnet-mixed.yml"),
        case(
            "dotnet-solution-projects",
            FRONTEND_FIXTURE,
            "dotnet-solution-projects.yml",
        ),
    ]);
    let report = assert_saved_fixture_report(
        "test_correspondence_frontends",
        &cases,
        &[],
        &["--timeout", "60"],
    );
    let import_only = "csharp/tests/Library.Tests/ImportOnlyTests.cs";
    for key in ["dotnet-projects", "dotnet-solution-projects"] {
        let projects = &report[key];
        assert_eq!(projects["exitCode"], 1, "{projects}");
        let findings = projects["report"]["rules"].as_array().unwrap();
        assert_eq!(findings.len(), 1, "{projects}");
        assert_eq!(findings[0]["file"], import_only, "{projects}");
    }
    let mixed = &report["dotnet-mixed"];
    assert_eq!(mixed["exitCode"], 1, "{mixed}");
    let mixed_findings = mixed["report"]["rules"].as_array().unwrap();
    assert_eq!(mixed_findings.len(), 2, "{mixed}");
    assert_eq!(
        mixed_findings[0]["file"], "csharp/src/Library/Uncovered.cs",
        "{mixed}"
    );
    let mut paths = std::collections::BTreeSet::new();
    for (label, _) in FRONTEND_PROFILES {
        let results = &report[label];
        assert_eq!(results["exitCode"], 1, "{results}");
        let findings = results["report"]["rules"].as_array().unwrap();
        paths.extend(
            findings
                .iter()
                .map(|finding| finding["file"].as_str().unwrap()),
        );
    }
    assert_eq!(
        paths,
        std::collections::BTreeSet::from([
            import_only,
            "python/tests/test_foreign.py",
            "python/tests/test_other.py",
            "python/tests/test_orphan.py",
            "python_custom/tests/integration/scenario.py",
            "go/constraint_test.go",
            "go/generic_test.go",
            "go/other_test.go",
            "go/orphan_test.go",
            "go/rng_test.go",
            "go/shadowed_test.go",
            "java/src/test/java/example/QualifiedOnlyTest.java",
            "kotlin/src/test/kotlin/example/AliasOnlyTest.kt",
            "kotlin/src/test/kotlin/example/ConstructorShadowTest.kt",
            "kotlin/src/test/kotlin/example/CatchShadowTest.kt",
            "kotlin/src/test/kotlin/example/EnumShadowTest.kt",
            "kotlin/src/test/kotlin/example/DoWhileShadowTest.kt",
            "kotlin/src/test/kotlin/example/PrivateFunctionTest.kt",
            "kotlin/src/test/kotlin/example/QualifiedOnlyTest.kt",
            "kotlin/src/test/kotlin/example/ShadowOnlyTest.kt",
            "kotlin/src/test/kotlin/example/WhenShadowTest.kt",
            "kotlin/src/test/kotlin/example/WidgetReceiverTest.kt",
        ]),
        "{report}"
    );
}

#[test]
fn test_correspondence_reads_kotlin_multiplatform_source_sets() {
    let report = assert_saved_fixture_report(
        "test_correspondence_kotlin_multiplatform",
        &[case(
            "multiplatform",
            "test-cases/rules/test-correspondence/kotlin-multiplatform",
            ".no-mistakes.yml",
        )],
        &[],
        &[],
    );
    // A `jvmTest` file covers a `jvmMain` or a `commonMain` source.
    let files: Vec<_> = report["multiplatform"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["file"].as_str().unwrap())
        .collect();
    assert_eq!(
        files,
        [
            "shared/src/jvmMain/kotlin/example/Lonely.kt",
            "shared/src/jvmTest/kotlin/example/GhostTest.kt",
        ]
    );
}

#[test]
fn test_correspondence_suggests_the_test_directory_of_the_source_set() {
    let root = "test-cases/rules/test-correspondence/suggested-paths";
    let report = assert_saved_fixture_report(
        "test_correspondence_suggested_paths",
        &[
            case("default", root, ".no-mistakes.yml"),
            case("configured", root, "configured.yml"),
        ],
        &[],
        &[],
    );
    let suggested = |label: &str| -> Vec<String> {
        report[label]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|finding| finding["message"].as_str().unwrap())
            .map(|message| message.rsplit(' ').next().unwrap().to_string())
            .collect()
    };
    assert_eq!(
        suggested("default"),
        [
            "app/src/commonTest/kotlin/example/SharedTest.kt",
            "app/src/jvmTest/kotlin/example/EngineTest.kt",
            "app/src/test/kotlin/example/PlainTest.kt",
            "app/tools/LooseTest.kt",
            "server/src/test/java/example/PlainTest.java",
        ]
    );
    assert_eq!(
        suggested("configured"),
        [
            "app/src/jvmTest/kotlin/example/EngineTest.kt",
            "app/src/integrationTest/kotlin/example/PlainTest.kt",
        ]
    );
}

#[test]
fn test_correspondence_maps_eslint_plugin_layout() {
    let root = "test-cases/rules/test-correspondence/eslint-plugin-layout";
    let report = assert_saved_fixture_report(
        "test_correspondence_eslint_plugin_layout",
        &[
            case("before", root, "before.yml"),
            case("mapped", root, ".no-mistakes.yml"),
        ],
        &[],
        &[],
    );
    assert_eq!(report["before"]["exitCode"], 1, "{report}");
    let before_files: Vec<_> = report["before"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["file"].as_str().unwrap())
        .collect();
    assert_eq!(
        before_files,
        ["test/orphan-rule.test.mjs", "test/sample-rule.test.mjs"]
    );
    assert_eq!(report["mapped"]["exitCode"], 1, "{report}");
    let mapped_files: Vec<_> = report["mapped"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["file"].as_str().unwrap())
        .collect();
    assert_eq!(mapped_files, ["test/orphan-rule.test.mjs"]);
}

#[test]
fn test_correspondence_split_javascript_suites_check_json_snapshot() {
    let report = assert_saved_fixture_report(
        "test_correspondence_split_javascript_suites",
        &[
            case(
                "before",
                "test-cases/rules/test-correspondence/split-javascript-suites/before",
                ".no-mistakes.yml",
            ),
            case(
                "after",
                "test-cases/rules/test-correspondence/split-javascript-suites/after",
                ".no-mistakes.yml",
            ),
        ],
        &[],
        &[],
    );
    assert_eq!(report["before"]["exitCode"], 1, "{report}");
    assert_eq!(report["after"]["exitCode"], 1, "{report}");
    for (phase, expected) in [
        (
            "before",
            &[
                "ci/other.test.mts",
                "tests/js/diagnostics.test.js",
                "tests/js/orphan.test.js",
            ][..],
        ),
        (
            "after",
            &["ci/other.test.mts", "tests/js/orphan.test.js"][..],
        ),
    ] {
        let files: Vec<_> = report[phase]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|finding| finding["file"].as_str().unwrap())
            .collect();
        assert_eq!(files, expected, "{report}");
    }
}

#[test]
fn test_correspondence_php_accepts_phpunit_mock_targets() {
    let report = assert_saved_fixture_report(
        "test_correspondence_php_mock",
        &[case(
            "php-mock",
            "test-cases/rules/test-correspondence/php-mock",
            ".no-mistakes.yml",
        )],
        &[],
        &[],
    );
    let result = &report["php-mock"];
    assert_eq!(result["exitCode"], 1, "{result}");
    let files: Vec<_> = result["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["file"].as_str().unwrap())
        .collect();
    assert_eq!(files, ["tests/FigTest.php"], "{result}");
}

#[test]
fn test_correspondence_used_reexports() {
    let root = "test-cases/rules/test-correspondence/reexports";
    let report = assert_saved_fixture_report(
        "test_correspondence_used_reexports",
        &[
            case("forward", root, ".no-mistakes.yml"),
            case("reverse", root, "reverse.yml"),
        ],
        &[],
        &[],
    );
    let forward = &report["forward"]["report"];
    let reverse = &report["reverse"]["report"];
    let findings = forward["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 3, "{forward}");
    assert_eq!(findings[0]["file"], "hue.test.mts");
    assert_eq!(findings[0]["target"], "unanalyzable");
    assert_eq!(findings[1]["file"], "ochre.test.mts");
    assert_eq!(findings[2]["file"], "violet.test.mts");
    assert_eq!(reverse["advisories"][0], findings[0]);
    assert_eq!(reverse["rules"].as_array().unwrap(), &findings[1..]);
}

#[test]
fn test_correspondence_export_reads_follow_out_of_scope_barrels() {
    let (_, root, config) = case(
        "scoped",
        "test-cases/rules/test-correspondence/reexports",
        "scoped.yml",
    );
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .current_dir(&root)
        .args([
            "--lock-timeout",
            "0",
            "--jobs",
            "1",
            "--verbose-timings",
            "check",
            "--root",
        ])
        .arg(&root)
        .arg("--config")
        .arg(&config)
        .args(["--format", "json"])
        .output()
        .expect("run scoped export reads");
    let timings = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{timings}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        r#"{"advisories":[],"codebase":[],"integration":[],"queues":[],"react":[],"rules":[],"warnings":[]}"#
    );
    // amber.test -> index -> palette -> five producers. The remaining eight
    // modules still get ordinary graph facts, including parse diagnostics.
    for counter in [
        "check.export_read_files: 8",
        "parse.files: 16",
        "parse.files_after_extract: 16",
    ] {
        assert!(
            timings
                .lines()
                .any(|line| line.strip_prefix("[work] ") == Some(counter)),
            "{counter}: {timings}"
        );
    }
}

#[test]
fn integration_subject_can_live_in_a_declared_test_module() {
    let reports = assert_saved_fixture_report(
        "test_correspondence_integration_children",
        &[case(
            "suite",
            "test-cases/rules/test-correspondence/integration-children",
            ".no-mistakes.yml",
        )],
        &[],
        &[],
    );
    let findings = reports["suite"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["file"], "tests/unrelated.rs");
}

#[path = "cli_test_correspondence_origins.rs"]
mod origins;
