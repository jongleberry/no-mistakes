use super::{assert_saved_fixture_report, c};

#[test]
fn integration_test_no_mocks_json_matches_snapshot() {
    let fixture = "integration-test-no-mocks/fixture";
    let disabled = format!("{fixture}/suppression");
    let unknown = "integration-test-no-mocks/unit-fixture/playwright-unreadable-dir";
    let reports = assert_saved_fixture_report(
        "integration_test_no_mocks",
        &[
            c("mocked", fixture, ".no-mistakes.yml"),
            c(
                "replaced_require",
                "integration-test-no-mocks/replaced-require",
                ".no-mistakes.yml",
            ),
            c("unreadable_dir", unknown, ".no-mistakes.yml"),
            c("missing_project", unknown, "missing.yml"),
            c("absent_project", unknown, "absent.yml"),
            c("undefined_match", unknown, "undefined-match.yml"),
            c("undefined_ignore", unknown, "undefined-ignore.yml"),
            c("undefined_spread", unknown, "undefined-spread.yml"),
            c("dynamic_match", unknown, "dynamic-match.yml"),
            c("commonjs_type", unknown, "commonjs-type.yml"),
            c("empty_class", unknown, "empty-class.yml"),
            c("disable_lines", &disabled, "../.no-mistakes.yml"),
        ],
        &[],
        &[],
    );
    let result = &reports["disable_lines"];
    assert_eq!(result["exitCode"], 1);
    let findings = result["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{result}");
    assert_eq!(
        findings[0]["file"],
        "integration-tests/web-api/mocks.test.mts"
    );
    assert_eq!(findings[0]["line"], 4);
}

#[test]
fn integration_test_no_mocks_reports_all_loader_forms() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/integration-test-no-mocks/require-loaders");
    let run = |config: &str| {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args([
                "check",
                "--root",
                root.to_str().unwrap(),
                "--config",
                config,
                "--format",
                "json",
            ])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{config}");
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    fn pairs(items: &serde_json::Value) -> Vec<(&str, u64)> {
        items
            .as_array()
            .unwrap()
            .iter()
            .map(|f| (f["file"].as_str().unwrap(), f["line"].as_u64().unwrap()))
            .collect()
    }
    let proven = [
        ("integration-tests/require-cases.test.mts", 17),
        ("integration-tests/require-cases.test.mts", 20),
        ("integration-tests/require-cases.test.mts", 24),
        ("integration-tests/require-cases.test.mts", 29),
        ("integration-tests/require-cases.test.mts", 32),
        ("integration-tests/require-cases.test.mts", 34),
    ];
    let unknown = [
        ("integration-tests/dynamic-require.test.mts", 5),
        ("integration-tests/dynamic-require.test.mts", 6),
        ("integration-tests/dynamic-require.test.mts", 7),
        ("integration-tests/dynamic-require.test.mts", 8),
        ("integration-tests/imported-require.test.mts", 2),
        ("integration-tests/require-cases.test.mts", 4),
        ("integration-tests/require-cases.test.mts", 44),
        ("integration-tests/unknown-member.test.mts", 2),
    ];
    let default = run(".no-mistakes.yml");
    let mut default_expected = proven.to_vec();
    default_expected.extend(unknown);
    default_expected.sort_unstable();
    assert_eq!(pairs(&default["rules"]), default_expected, "{default:#?}");
    for item in default["rules"].as_array().unwrap() {
        let is_unknown = unknown.contains(&(
            item["file"].as_str().unwrap(),
            item["line"].as_u64().unwrap(),
        ));
        assert_eq!(
            item.get("target").and_then(|v| v.as_str()),
            is_unknown.then_some("unanalyzable"),
            "{item:#?}"
        );
    }
    let advised = run("advise-unanalyzable.yml");
    assert_eq!(pairs(&advised["rules"]), proven, "{advised:#?}");
    assert!(
        unknown
            .iter()
            .all(|pair| pairs(&advised["advisories"]).contains(pair)),
        "{advised:#?}"
    );
    let ignored = run("ignore-unanalyzable.yml");
    assert_eq!(pairs(&ignored["rules"]), proven, "{ignored:#?}");
    assert!(
        unknown
            .iter()
            .all(|pair| !pairs(&ignored["advisories"]).contains(pair)),
        "{ignored:#?}"
    );
}

#[test]
fn bun_rule_selectors_match_their_own_projects() {
    let dir = "integration-test-no-mocks/bun-selectors";
    let reports = assert_saved_fixture_report(
        "bun_rule_selectors",
        &[
            c("bun", dir, "bun.yml"),
            c("both", dir, "both.yml"),
            c("vitest", dir, "vitest.yml"),
            c("excluded", dir, "excluded.yml"),
            c("empty", dir, "empty.yml"),
            c("vitest_empty", dir, "vitest-empty.yml"),
            c("unknown", dir, "unknown.yml"),
            c("vitest_unknown", dir, "vitest-unknown.yml"),
        ],
        &[],
        &[],
    );
    for (case, expected) in [("bun", 8), ("vitest", 2)] {
        assert_eq!(
            reports[case]["report"]["rules"].as_array().unwrap().len(),
            expected
        );
    }
    for case in ["empty", "vitest_empty", "both", "bun", "vitest"] {
        assert_eq!(
            reports[case]["report"]["warnings"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
    }
}
