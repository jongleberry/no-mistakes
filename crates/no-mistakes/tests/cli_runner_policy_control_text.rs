use std::process::Command;

#[test]
fn validation_error_output_is_inert_in_human_and_json_modes() {
    let root = crate::check_json_snapshot::rules_path(
        "options-audit",
        "fixture",
        "github-actions-validation",
    );
    let lock_dir = tempfile::tempdir().unwrap();
    for format in ["human", "json"] {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["check", "--format", format, "--root"])
            .arg(&root)
            .arg("--config")
            .arg(root.join("5683.yml"))
            .env("NO_MISTAKES_LOCK_DIR", lock_dir.path())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert!(
            output.stdout.is_empty(),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert_eq!(
            stderr,
            concat!(
                "error: 5683.yml:8: invalid options for rule `github-actions-runner-policy` at ",
                "options.requiredJobs.ci.yml:build\n",
                r"\u{3a}:error::injected\u{1b}[31m: ",
                "conflicts with another selector for the same job (`fleet-large` vs `fleet-small`)\n"
            ),
            "{format}"
        );
        assert!(!stderr.contains("::error"));
        assert!(!stderr.contains('\u{1b}'));
        assert!(stderr
            .lines()
            .all(|line| !line.trim_start().starts_with("::")));
        assert_eq!(stderr.lines().count(), 2);
    }
}

#[test]
fn text_formats_escape_runner_controls_and_json_preserves_them() {
    let root = crate::check_json_snapshot::rules_path(
        "github-actions-runner-policy",
        "fixture",
        "control-text",
    );
    for format in ["human", "md", "json"] {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["check", "--format", format, "--root"])
            .arg(&root)
            .arg("--config")
            .arg(root.join("config.yml"))
            .output()
            .unwrap();
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert_eq!(output.status.code(), Some(1), "{stdout}");
        if format == "json" {
            let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
            assert!(report["rules"][0]["message"]
                .as_str()
                .unwrap()
                .contains("fleet\nforged\u{1b}[31m"));
        } else {
            let expected = if format == "md" {
                r"fleet\\nforged\\u{1b}\[31m"
            } else {
                r"fleet\nforged\u{1b}[31m"
            };
            assert!(stdout.contains(expected), "{stdout}");
            assert!(!stdout.contains("forged\u{1b}"));
            assert!(!stdout.contains("fleet\nforged"));
        }
    }
}

#[test]
fn text_neutralizes_workflow_markers_without_changing_json() {
    let root = crate::check_json_snapshot::rules_path(
        "github-actions-runner-policy",
        "fixture",
        "control-text",
    );
    for format in ["human", "md", "json"] {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["check", "--format", format, "--root"])
            .arg(&root)
            .arg("--config")
            .arg(root.join("marker-config.yml"))
            .output()
            .unwrap();
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert_eq!(output.status.code(), Some(1), "{stdout}");
        if format == "json" {
            let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
            let message = report["rules"][0]["message"].as_str().unwrap();
            assert!(message.starts_with("first ::notice inert\nsecond ##[notice] inert: "));
        } else {
            let expected = if format == "md" {
                r"first \:\:notice inert\\nsecond \\u{23}\#\[notice\] inert"
            } else {
                r"first ::notice inert\nsecond \u{23}#[notice] inert"
            };
            assert!(stdout.contains(expected), "{stdout}");
            // A runner reads `::` as a command only at the start of a line.
            assert!(!stdout
                .lines()
                .any(|line| line.trim_start().starts_with("::")));
            assert!(!stdout.contains("##[notice]"));
        }
    }
}

#[test]
fn markdown_renders_message_markup_as_literal_text() {
    use pulldown_cmark::{Event, Parser, Tag};
    let root = crate::check_json_snapshot::rules_path(
        "github-actions-runner-policy",
        "fixture",
        "control-text",
    );
    let run = |format| {
        Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["check", "--format", format, "--root"])
            .arg(&root)
            .arg("--config")
            .arg(root.join("markdown-config.yml"))
            .output()
            .unwrap()
    };
    let output = run("md");
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let rules = stdout
        .split("## rules\n")
        .nth(1)
        .unwrap()
        .split("## integration\n")
        .next()
        .unwrap();
    assert!(rules.contains(r"\$formula\$"), "{rules}");
    let mut text = String::new();
    for event in Parser::new(rules) {
        match event {
            Event::Start(Tag::Link { .. } | Tag::Emphasis | Tag::Strong)
            | Event::Html(_)
            | Event::InlineHtml(_) => panic!("markup was interpreted: {event:?}"),
            Event::Text(content) => text.push_str(&content),
            _ => {}
        }
    }
    let message = "[inert](https://example.invalid) **strong** <b>html</b> `code` &copy; $formula$";
    assert!(text.contains(message), "{text}");
    let json = run("json");
    let report: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert!(report["rules"][0]["message"]
        .as_str()
        .unwrap()
        .starts_with(&format!("{message}: ")));
}
