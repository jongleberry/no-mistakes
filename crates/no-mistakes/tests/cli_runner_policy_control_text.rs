use std::process::Command;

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
            assert!(stdout.contains(r"fleet\nforged\u{1b}[31m"), "{stdout}");
            assert!(!stdout.contains("forged\u{1b}"));
            assert!(!stdout.contains("fleet\nforged"));
        }
    }
}
