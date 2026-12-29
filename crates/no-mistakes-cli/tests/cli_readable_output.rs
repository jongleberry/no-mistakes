//! Text that a person or an agent reads names a place once, and no Rust type.

use std::path::PathBuf;
use std::process::Command;

fn case(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-output")
        .join(name)
        .canonicalize()
        .unwrap()
}

fn run(case_name: &str, args: &[&str]) -> (Option<i32>, String, String) {
    let locks = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--jobs", "1"])
        .args(args)
        .arg("--root")
        .arg(case(case_name))
        .env("NO_MISTAKES_LOCK_DIR", locks.path())
        .output()
        .unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (
        output.status.code(),
        text(output.stdout),
        text(output.stderr),
    )
}

fn assert_snapshot(name: &str, text: &str) {
    insta::with_settings!({
        snapshot_path => "common/snapshots",
        prepend_module_to_snapshot => false,
        omit_expression => true,
    }, {
        insta::assert_snapshot!(name, text);
    });
}

#[test]
fn a_finding_shows_its_location_once() {
    for format in ["human", "md"] {
        let (code, stdout, stderr) = run("human-locations", &["check", "--format", format]);
        assert_eq!(code, Some(1), "{stderr}");
        // The host-port advice has to stay copyable.
        let advice = if format == "md" {
            r"127\.0\.0\.1\:\:5432"
        } else {
            "127.0.0.1::5432"
        };
        assert!(stdout.contains(advice), "{stdout}");
        assert_snapshot(&format!("readable_locations_{format}"), &stdout);
    }
}

#[test]
fn a_new_baseline_row_keeps_the_column_of_its_message() {
    for format in ["human", "md", "paths"] {
        let (code, stdout, stderr) = run("new-baseline-rows", &["check", "--format", format]);
        assert_eq!(code, Some(1), "{stderr}");
        assert_snapshot(&format!("readable_new_baseline_row_{format}"), &stdout);
    }
}

#[test]
fn json_messages_keep_their_location() {
    let (code, stdout, stderr) = run("human-locations", &["check", "--format", "json"]);
    assert_eq!(code, Some(1), "{stderr}");
    let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let messages: Vec<_> = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["message"].as_str().unwrap())
        .collect();
    for prefix in [
        ".github/workflows/ci.yml:10: ",
        "benchmarks/orders.sql:1:1: ",
        "config/app.yml: ",
    ] {
        assert!(
            messages.iter().any(|message| message.starts_with(prefix)),
            "{prefix}: {messages:#?}"
        );
    }
}

#[test]
fn a_config_error_names_the_field_and_the_accepted_shapes() {
    let mut errors = String::new();
    for name in [
        "argument-without-condition",
        "depth-as-text",
        "env-unused-blank-allow",
        "live-scan-root-file-type",
        "live-scan-root-function",
        "project-as-text",
        "queue-factory-typo",
        "queue-include-tests-shape",
        "queue-retention-blank-require",
        "root-empty-selector",
        "root-unknown-field",
        "rule-as-text",
        "target-argument-typo",
        "target-empty-selector",
        "target-without-selector",
        "test-config-shape",
    ] {
        let config = format!("{name}.yml");
        let (code, stdout, stderr) = run("option-errors", &["check", "--config", &config]);
        assert_eq!(code, Some(2), "{name}: {stdout}{stderr}");
        for internal in ["untagged enum", "struct ", "usize", "u64"] {
            assert!(!stderr.contains(internal), "{name}: {stderr}");
        }
        errors.push_str(&stderr);
    }
    let root = case("option-errors");
    let errors = errors.replace(root.to_str().unwrap(), "<root>");
    assert_snapshot("readable_option_errors", &errors);
}

#[test]
fn a_syntax_error_gives_the_line_and_the_path_from_the_root() {
    let broken = "src/broken.ts";
    let error = format!("{broken}:2:14: syntax error: Unexpected token");
    for command in [
        &["symbols", broken][..],
        &["exports-of", broken],
        &["exports-of", broken, "--no-importers"],
        &["dead-exports", broken],
        &["resolve-check", broken],
        &["registry-extension", broken],
    ] {
        let (code, stdout, stderr) = run("syntax-errors", command);
        assert_eq!(code, Some(2), "{command:?}: {stdout}{stderr}");
        assert_eq!(stderr.trim_end(), format!("error: {error}"), "{command:?}");
    }
}

#[test]
fn a_playwright_syntax_error_gives_the_path_from_the_root() {
    for (name, args, error) in [
        (
            "page",
            &["playwright", "check"][..],
            "web/app/page.tsx:1:14",
        ),
        (
            "page",
            &["check", "--config", "unique-test-ids.yml"],
            "web/app/page.tsx:1:14",
        ),
        ("spec", &["playwright", "check"], "tests/save.spec.ts:3:7"),
    ] {
        let case_name = format!("playwright-syntax-errors/{name}");
        let (_, stdout, stderr) = run(&case_name, args);
        let root = case(&case_name);
        assert!(
            stderr.contains(&format!("{error}: syntax error: Unexpected token")),
            "{args:?}: {stdout}{stderr}"
        );
        assert!(!stderr.contains(root.to_str().unwrap()), "{stderr}");
    }
}

#[test]
fn a_warning_about_an_unread_file_gives_its_position_and_what_the_parser_expects() {
    let root = "../nextjs-fetches/react-unread-child/fixture";
    for (name, args) in [
        ("analyze", &["react", "analyze", "app/child/page.tsx"][..]),
        (
            "check",
            &["react", "check", "app/child/page.tsx", "--assert-no-fetch"],
        ),
    ] {
        let (code, stdout, stderr) = run(root, args);
        let output = format!("exit {}\n{stdout}{stderr}", code.unwrap());
        assert_snapshot(&format!("readable_unread_file_react_{name}"), &output);
    }
}

#[test]
fn a_report_that_names_the_broken_file_does_not_repeat_it() {
    let position = "2:14: syntax error: Unexpected token";
    let (_, stdout, stderr) = run("syntax-errors", &["importers", "src/page.ts"]);
    let report: serde_json::Value =
        serde_json::from_str(&stdout).unwrap_or_else(|_| panic!("{stderr}"));
    assert_eq!(report["incompleteFiles"][0]["file"], "src/broken.ts");
    assert_eq!(report["incompleteFiles"][0]["message"], position);

    let dynamodb = "../rules/dynamodb-access-safety/fixture/coverage-extra";
    let (_, stdout, _) = run(dynamodb, &["dynamodb", "analyze", "--format", "json"]);
    assert!(
        stdout.contains(r#""parseError": "2:24: syntax error: Unexpected token""#),
        "{stdout}"
    );

    let (code, _, stderr) = run("syntax-errors", &["check"]);
    assert_eq!(code, Some(1), "{stderr}");
    assert!(
        stderr.contains(&format!("`src/broken.ts` failed to parse: {position}")),
        "{stderr}"
    );
    assert!(!stderr.contains("OxcDiagnostic"), "{stderr}");
}

#[test]
fn a_storybook_syntax_error_names_the_file_that_failed() {
    let (_, stdout, stderr) = run("storybook-syntax-errors/broken-component", &["check"]);
    assert!(
        stdout.contains(
            "Storybook coverage of `HealthyCard` is unknown because `src/BrokenWidget.tsx` could not be analyzed. Fix the syntax or read error in `src/BrokenWidget.tsx`"
        ),
        "{stdout}{stderr}"
    );
    assert!(!stdout.contains("selected story"), "{stdout}");
    assert!(!stdout.contains("malformed story syntax"), "{stdout}");

    let (_, stdout, stderr) = run("storybook-syntax-errors/malformed-story", &["check"]);
    assert!(
        stdout.contains(
            "Storybook coverage of `HealthyCard` is unknown because selected story `src/Broken.stories.tsx` could not be analyzed. Fix the syntax or read error in `src/Broken.stories.tsx`"
        ),
        "{stdout}{stderr}"
    );
}

#[test]
fn forbidden_calls_shows_application_number_only_when_configured_more_than_once() {
    let (code, stdout, stderr) = run(
        "forbidden-calls-numbering",
        &["check", "--config", "single-unnamed.yml"],
    );
    assert_eq!(code, Some(1), "{stderr}");
    assert!(
        stdout.contains("forbidden call: global `fetch`"),
        "{stdout}"
    );
    assert!(!stdout.contains("application #"), "{stdout}");

    let (code, stdout, stderr) = run(
        "forbidden-calls-numbering",
        &["check", "--config", "single-named.yml"],
    );
    assert_eq!(code, Some(1), "{stderr}");
    assert!(
        stdout.contains("forbidden call (no-network): global `fetch`"),
        "{stdout}"
    );
    assert!(!stdout.contains("application #"), "{stdout}");

    let (code, stdout, stderr) = run(
        "forbidden-calls-numbering",
        &["check", "--config", "multiple.yml"],
    );
    assert_eq!(code, Some(1), "{stderr}");
    assert!(
        stdout.contains("forbidden call (application #1): global `fetch`"),
        "{stdout}"
    );
    assert!(
        stdout.contains("forbidden call (no-network, application #2): global `fetch`"),
        "{stdout}"
    );
}

#[test]
fn closed_check_pipe_reports_an_output_error() {
    let locks = tempfile::tempdir().unwrap();
    for format in ["json", "yml", "human", "md", "paths", "github"] {
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["--jobs", "1", "check", "--format", format, "--root"])
            .arg(case("closed-pipe"))
            .env("NO_MISTAKES_LOCK_DIR", locks.path())
            .stdout(writer)
            .output()
            .unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(2), "{format}: {stderr}");
        assert!(
            stderr.contains("writing check report to stdout"),
            "{format}: {stderr}"
        );
    }
}
