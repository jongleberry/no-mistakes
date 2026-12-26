use super::*;

#[derive(Debug)]
struct FormattingError;

impl std::fmt::Display for FormattingError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Force a competing diagnostic exactly while the reporter formats its
        // error. The prefix and message must remain one complete stderr line.
        let marker = b"formatting marker\n";
        // Match detached diagnostic writes without re-entering stderr's formatter.
        assert_eq!(
            // SAFETY: marker is readable for marker.len() bytes throughout this synchronous stderr write.
            unsafe { nix::libc::write(2, marker.as_ptr().cast(), marker.len()) },
            marker.len() as isize
        );
        formatter.write_str("formatted failure")
    }
}

impl std::error::Error for FormattingError {}

#[test]
fn error_log_escaping_neutralizes_commands_and_controls() {
    assert_eq!(escape_error_log("ordinary error"), "ordinary error");
    assert_eq!(
        escape_error_log("crate::module address [::1]"),
        "crate::module address [::1]"
    );
    assert_eq!(
        escape_error_log("plain\n  ::error::injected\u{1b}[31m ##[notice]"),
        "plain\n  \\u{3a}:error::injected\\u{1b}[31m \\u{23}#[notice]"
    );
}

#[test]
fn error_formatting_subprocess_helper() {
    if std::env::var_os("NO_MISTAKES_ERROR_FORMATTING_HELPER").is_none() {
        return;
    }
    let error = anyhow::Error::new(FormattingError);
    let code = report_error(&error, &CliErrorOutput::new(false));
    assert_eq!(code, ExitCode::from(2));
    #[expect(
        clippy::exit,
        reason = "The parent checks the CLI error status after formatting stderr"
    )]
    std::process::exit(2);
}

#[test]
fn error_report_formats_the_complete_line_before_writing_stderr() {
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            &super::helper_filter(module_path!(), "error_formatting_subprocess_helper"),
            "--nocapture",
        ])
        .env("NO_MISTAKES_ERROR_FORMATTING_HELPER", "1")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "formatting marker\nerror: formatted failure\n"
    );
}

#[test]
fn error_report_json_subprocess_helper() {
    if std::env::var_os("NO_MISTAKES_ERROR_JSON_HELPER").is_none() {
        return;
    }
    let error: anyhow::Error = std::io::Error::new(
        std::io::ErrorKind::TimedOut,
        "deadline\n::error::injected\u{1b}[31m",
    )
    .into();
    let code = report_error(&error, &CliErrorOutput::new(true));
    assert_eq!(code, ExitCode::from(124));
    use std::io::Write;
    std::io::stdout().flush().unwrap();
    #[expect(
        clippy::exit,
        reason = "The parent checks the timeout status after flushing JSON"
    )]
    std::process::exit(124);
}

#[test]
fn error_report_json_preserves_controls_that_stderr_escapes() {
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            &super::helper_filter(module_path!(), "error_report_json_subprocess_helper"),
            "--nocapture",
        ])
        .env("NO_MISTAKES_ERROR_JSON_HELPER", "1")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(124));
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        concat!(
            "error: deadline\n",
            r"\u{3a}:error::injected\u{1b}[31m",
            "\n"
        )
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let json = stdout
        .lines()
        .find(|line| line.starts_with('{'))
        .unwrap_or_else(|| panic!("stdout should contain the JSON report: {stdout}"));
    let report: serde_json::Value = serde_json::from_str(json).unwrap();
    assert_eq!(report["error"]["kind"], "deadline");
    assert_eq!(
        report["error"]["message"],
        "deadline\n::error::injected\u{1b}[31m"
    );
}
