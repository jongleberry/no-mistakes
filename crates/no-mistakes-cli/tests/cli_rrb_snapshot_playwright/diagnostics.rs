use super::c;

#[test]
fn playwright_test_flow_stderr_keeps_incomplete_diagnostics_on_one_line() {
    let (_, root, config) = c("stderr", "playwright-test-flow/stderr", ".no-mistakes.yml");
    for format in ["json", "github", "human", "yml", "md", "paths"] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["check", "--root"])
            .arg(&root)
            .arg("--config")
            .arg(&config)
            .args(["--format", format])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{format}: {output:?}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(
            stderr.lines().any(|line| {
                line.starts_with("incomplete playwright-test-flow")
                    && line.contains(r"./missing\nfixture")
            }),
            "{format}: {stderr}"
        );
        if format == "json" {
            let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            let message = report["incomplete"][0]["message"].as_str().unwrap();
            assert!(message.contains("./missing\nfixture"), "{report}");
        }
    }
}

#[test]
fn playwright_test_flow_escapes_findings_and_matcher_warnings_in_logs() {
    let (_, root, config) = c(
        "renderer",
        "playwright-test-flow/renderer",
        ".no-mistakes.yml",
    );
    for format in [None, Some("human"), Some("md"), Some("paths"), Some("json")] {
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
        command
            .args(["check", "--root"])
            .arg(&root)
            .arg("--config")
            .arg(&config);
        if let Some(format) = format {
            command.args(["--format", format]);
        }
        let output = command.output().unwrap();
        assert_eq!(output.status.code(), Some(1), "{format:?}: {output:?}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(
            stderr.lines().any(|line| {
                line.starts_with(r"playwright\u{2028}config.ts:")
                    && line.contains("Playwright testMatch cannot be fully analyzed")
            }),
            "{format:?}: {stderr}"
        );
        assert!(!stderr.contains('\u{2028}'), "{stderr}");
        let stdout = String::from_utf8(output.stdout).unwrap();
        if format == Some("json") {
            let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
            assert_eq!(
                report["rules"][0]["file"],
                "e2e/sample\u{2028}record-##[sample].spec.ts"
            );
            assert!(
                report["warnings"][0]
                    .as_str()
                    .unwrap()
                    .starts_with("playwright\u{2028}config.ts:"),
                "{report}",
            );
        } else if format == Some("paths") {
            assert_eq!(
                stdout.lines().collect::<Vec<_>>(),
                [r"e2e/sample\u{2028}record-\u{23}#[sample].spec.ts:4"]
            );
        } else if format.is_some() {
            assert!(!stdout.contains("##["), "{format:?}: {stdout}");
            assert!(
                stdout.contains(r"e2e/sample\u{2028}record-\u{23}#[sample].spec.ts"),
                "{format:?}: {stdout}"
            );
        }
    }
}

#[test]
fn playwright_test_flow_fixture_covers_paths_format_for_an_existing_rule() {
    let (_, root, config) = c(
        "renderer-existing-rule",
        "playwright-test-flow/renderer",
        ".no-mistakes-paths.yml",
    );
    for format in ["paths", "json"] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["check", "--root"])
            .arg(&root)
            .arg("--config")
            .arg(&config)
            .args(["--format", format])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let stdout = String::from_utf8(output.stdout).unwrap();
        if format == "paths" {
            assert_eq!(
                stdout.trim_end(),
                r"e2e/sample\u{2028}record-\u{23}#[sample].spec.ts:1"
            );
        } else {
            let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
            assert_eq!(report["rules"][0]["rule"], "banned-paths");
            assert_eq!(
                report["rules"][0]["file"],
                "e2e/sample\u{2028}record-##[sample].spec.ts"
            );
        }
    }
}

#[test]
fn playwright_test_flow_parse_diagnostic_uses_a_relative_file_and_preserves_detail() {
    let (_, root, config) = c(
        "parse-error",
        "playwright-test-flow/fixture",
        ".no-mistakes-parse-error.yml",
    );
    for format in ["json", "github"] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["check", "--root"])
            .arg(&root)
            .arg("--config")
            .arg(&config)
            .args(["--format", format, "--lock-timeout", "0"])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{format}: {output:?}");
        let stdout = String::from_utf8(output.stdout).unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.starts_with("incomplete playwright-test-flow e2e/parse-error.spec.ts:"));
        assert!(stderr.contains("Expected `}` but found `EOF`"), "{stderr}");
        assert!(
            !stderr.contains(&no_mistakes_invocation::RepoPath::slash_os_display(&root)),
            "{stderr}"
        );
        if format == "json" {
            let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
            let failure = &report["incomplete"][0];
            assert_eq!(failure["file"], "e2e/parse-error.spec.ts");
            let message = failure["message"].as_str().unwrap();
            assert!(
                message.contains("Expected `}` but found `EOF`"),
                "{message}"
            );
            assert!(!message.contains("parse-error.spec.ts"), "{message}");
        } else {
            assert!(stdout
                .starts_with("::error file=e2e/parse-error.spec.ts,title=playwright-test-flow::"));
            assert!(stdout.contains("Expected `}` but found `EOF`"), "{stdout}");
        }
    }
}

#[test]
fn playwright_test_flow_proves_a_barrel_export_once_across_spec_files() {
    let (_, root, config) = c(
        "registrar-proofs",
        "playwright-test-flow/registrar-proofs",
        ".no-mistakes.yml",
    );
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(&config)
        .args([
            "--format",
            "json",
            "--jobs",
            "2",
            "--lock-timeout",
            "0",
            "--verbose-timings",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stderr = String::from_utf8(output.stderr).unwrap();
    let counter = stderr
        .lines()
        .find(|line| line.starts_with("[work] playwright.flow_registrar_proofs: "));
    assert_eq!(
        counter,
        Some("[work] playwright.flow_registrar_proofs: 1"),
        "{stderr}"
    );
}

#[test]
fn playwright_test_flow_uses_the_runtime_target_when_a_type_import_splits_one_specifier() {
    let (_, root, config) = c(
        "registrar-type-import",
        "playwright-test-flow/registrar-type-import",
        ".no-mistakes.yml",
    );
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(&config)
        .args(["--format", "json", "--lock-timeout", "0"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(report["incomplete"].is_null(), "{report}");
    assert_eq!(report["rules"].as_array().unwrap().len(), 2, "{report}");
    assert_eq!(report["rules"][0]["rule"], "playwright-test-flow");
    assert_eq!(report["rules"][0]["file"], "e2e/browse.spec.ts");
    assert_eq!(report["rules"][0]["line"], 7);
    assert!(
        report["rules"][0]["message"]
            .as_str()
            .unwrap()
            .contains("navigates without a user action"),
        "{report}"
    );
    assert_eq!(report["rules"][1]["line"], 8);
    assert!(
        report["rules"][1]["message"]
            .as_str()
            .unwrap()
            .contains("awaited web-first assertion"),
        "{report}"
    );
}

#[test]
fn wrapped_playwright_registrations_keep_their_route_names_and_relative_url_diagnostics() {
    let (_, root, _) = c(
        "local",
        "playwright-prefer-test-id-locators/local",
        ".no-mistakes.yml",
    );
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .current_dir(root)
        .args(["playwright", "check", "--json", "--profile", "ci"])
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["warnings"], serde_json::json!([
        "tests/e2e/wrapped-relative.spec.ts:4: cannot determine whether test.use changes the project page. Use a statically bound test and literal options."
    ]), "{report}");
    let visits = report["routes"][0]["testsDetail"].as_array().unwrap();
    let nested: Vec<_> = visits
        .iter()
        .filter(|visit| visit["file"] == "tests/e2e/unresolved.spec.ts")
        .map(|visit| visit["name"].as_str())
        .collect();
    assert_eq!(
        nested,
        [
            None,
            Some("captured page"),
            Some("nested fixtures"),
            Some("nested publish"),
            Some("nested review"),
            Some("publish from package"),
            Some("publish with alias"),
            Some("publish with custom fixture"),
            Some("verified publish"),
            Some("verified without fixtures"),
        ]
    );
    let helper_visits: Vec<_> = visits
        .iter()
        .filter(|visit| visit["file"] == "tests/e2e/titled-helper.spec.ts")
        .collect();
    assert_eq!(
        serde_json::json!(helper_visits),
        serde_json::json!([
            {"file": "tests/e2e/titled-helper.spec.ts", "describePath": ["setup steps"]},
            {"file": "tests/e2e/titled-helper.spec.ts", "name": "publish in steps"}
        ])
    );
    for kind in ["declaration", "arrow", "expression"] {
        let file = format!("tests/e2e/named-{kind}.spec.ts");
        let details: Vec<_> = visits
            .iter()
            .filter(|visit| visit["file"] == file)
            .collect();
        assert_eq!(
            serde_json::json!(details),
            serde_json::json!([
                {"file": file, "describePath": [format!("direct {kind}")]},
                {"file": file, "describePath": [format!("renamed {kind}")]},
                {"file": file, "describePath": [format!("direct {kind}")], "name": format!("direct {kind} test")},
                {"file": file, "describePath": [format!("renamed {kind}")], "name": format!("renamed {kind} test")}
            ])
        );
    }
    let rest: Vec<_> = visits
        .iter()
        .filter(|visit| visit["file"] == "tests/e2e/named-rest.spec.ts")
        .collect();
    assert_eq!(
        serde_json::json!(rest),
        serde_json::json!([
            {"file": "tests/e2e/named-rest.spec.ts"},
            {"file": "tests/e2e/named-rest.spec.ts", "name": "publish via rest"}
        ])
    );
    let function_visits: Vec<_> = visits
        .iter()
        .filter(|visit| {
            visit["file"] == "tests/e2e/forwarding.spec.ts"
                || visit["file"] == "tests/e2e/callback-helper.spec.ts"
        })
        .collect();
    assert_eq!(
        serde_json::json!(function_visits),
        serde_json::json!([
            {"file": "tests/e2e/callback-helper.spec.ts", "name": "publish through helper"},
            {"file": "tests/e2e/forwarding.spec.ts"},
            {"file": "tests/e2e/forwarding.spec.ts", "name": "publish through wrapper"}
        ])
    );
    for (file, name) in [
        ("tests/e2e/wrapped-fixture.spec.ts", "publish as editor"),
        ("tests/e2e/unresolved.spec.ts", "publish from package"),
        ("tests/e2e/unresolved.spec.ts", "publish with alias"),
        (
            "tests/e2e/unresolved.spec.ts",
            "publish with custom fixture",
        ),
        ("tests/e2e/indirect.spec.ts", "publish with options"),
        (
            "tests/e2e/indirect.spec.ts",
            "publish with wrapped callback",
        ),
        ("tests/e2e/titled-wrapper.spec.ts", "publish with fixture"),
        ("tests/e2e/titled-wrapper.spec.ts", "publish natively"),
    ] {
        assert!(
            visits
                .iter()
                .any(|visit| visit["file"] == file && visit["name"] == name),
            "{report}"
        );
    }
}
