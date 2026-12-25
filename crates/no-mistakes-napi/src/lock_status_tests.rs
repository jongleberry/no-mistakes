use super::async_task::{to_invocation_napi_error, ERROR_JSON_MARKER};
use super::lock_status_json_impl;
use serde_json::json;

#[test]
fn lock_status_reports_state_and_lock_file_and_rejects_unknown_options() {
    const CHILD: &str = "NO_MISTAKES_LOCK_STATUS_TEST_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let lock_dir = tempfile::tempdir().unwrap();
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "lock_status_tests::lock_status_reports_state_and_lock_file_and_rejects_unknown_options",
                "--nocapture",
            ])
            .env(CHILD, "1")
            .env("NO_MISTAKES_LOCK_DIR", lock_dir.path())
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success(),
            "isolated lock status test failed: {stdout}{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            stdout.contains("1 passed"),
            "isolated lock status child did not run the test: {stdout}"
        );
        return;
    }
    let report: serde_json::Value =
        serde_json::from_str(&lock_status_json_impl(json!({})).unwrap()).unwrap();
    assert_eq!(report["state"], "free");
    assert!(report["lockFile"].as_str().unwrap().ends_with(".lock"));
    assert!(report["holder"].is_null());
    assert!(lock_status_json_impl(json!({ "unknownField": true })).is_err());
}

#[test]
fn invocation_errors_append_a_machine_readable_report_to_the_message() {
    let plain = to_invocation_napi_error(anyhow::anyhow!("boom"));
    assert_eq!(plain.reason, "boom");
    let io: anyhow::Error = std::io::Error::from(std::io::ErrorKind::TimedOut).into();
    let structured = to_invocation_napi_error(io);
    let (message, report) = structured.reason.split_once(ERROR_JSON_MARKER).unwrap();
    assert!(!message.is_empty());
    let report: serde_json::Value = serde_json::from_str(report).unwrap();
    assert_eq!(report["kind"], "deadline");
    assert_eq!(report["exitCode"], 124);
}

#[test]
fn lock_timeout_napi_error_names_lock_timeout_and_keeps_kind_and_exit_75() {
    const CHILD: &str = "NO_MISTAKES_LOCK_TIMEOUT_NAPI_TEST_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let lock_dir = tempfile::tempdir().unwrap();
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "lock_status_tests::lock_timeout_napi_error_names_lock_timeout_and_keeps_kind_and_exit_75",
                "--nocapture",
            ])
            .env(CHILD, "1")
            .env("NO_MISTAKES_LOCK_DIR", lock_dir.path())
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success(),
            "isolated lock timeout test failed: {stdout}{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            stdout.contains("1 passed"),
            "isolated lock timeout child did not run the test: {stdout}"
        );
        return;
    }
    let _held = no_mistakes::invocation::InvocationGuard::acquire(
        no_mistakes::invocation::InvocationOptions::default(),
    )
    .unwrap();
    let options = no_mistakes::invocation::InvocationOptions {
        lock_timeout: Some(std::time::Duration::from_millis(1)),
        ..Default::default()
    };
    let error = no_mistakes::invocation::InvocationGuard::acquire(options)
        .err()
        .expect("second acquisition should time out");
    let structured = to_invocation_napi_error(error);
    let (message, report) = structured.reason.split_once(ERROR_JSON_MARKER).unwrap();
    assert!(message.contains("--lock-timeout"), "{message}");
    assert!(
        message.contains("--timeout limits the command itself"),
        "{message}"
    );
    let report: serde_json::Value = serde_json::from_str(report).unwrap();
    assert_eq!(report["kind"], "lock_timeout");
    assert_eq!(report["exitCode"], 75);
    assert_eq!(report["message"], message);
}
