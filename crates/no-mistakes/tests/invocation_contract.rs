use no_mistakes::diagnostics::{InvocationGuard, InvocationObserver};
use std::process::Command;

#[test]
fn cli_lock_status_and_diagnostics_hooks_use_invocation_crate() {
    let lock_dir = tempfile::tempdir().unwrap();
    let lock_file = lock_dir.path().join("invocation.lock");

    let run_status = || -> serde_json::Value {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["lock", "status", "--format", "json"])
            .env_remove("CARGO_BIN_EXE_no-mistakes")
            .env("NO_MISTAKES_LOCK_DIR", lock_dir.path())
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        serde_json::from_slice(&output.stdout).unwrap()
    };

    assert_eq!(run_status()["state"], "free");

    let held = no_mistakes::invocation::acquire_lock_at_path(&lock_file).unwrap();
    let report = run_status();
    assert_eq!(report["state"], "held", "{report}");
    drop(held);

    assert_eq!(run_status()["state"], "free");

    let observer = InvocationObserver::new(false);
    let _guard = InvocationGuard::install(observer);
    assert!(
        no_mistakes::invocation::hooks::current_observer().is_some(),
        "no-mistakes must register its diagnostics observer with no-mistakes-invocation"
    );

    let fixture_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/invocation/read-only-runtime/repo");
    let check_output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "check",
            "--format",
            "json",
            "--verbose-timings",
            "--lock-timeout",
            "0",
            "--root",
        ])
        .arg(&fixture_root)
        .env_remove("CARGO_BIN_EXE_no-mistakes")
        .output()
        .unwrap();
    assert!(check_output.status.success(), "{check_output:?}");
    let stderr = String::from_utf8_lossy(&check_output.stderr);
    assert!(stderr.contains("[timing] total:"), "{stderr}");
    if no_mistakes::invocation::platform::process_usage::peak_rss_kib().is_some() {
        assert!(stderr.contains("[memory] peak_rss_kib:"), "{stderr}");
        assert!(stderr.contains("[cpu] "), "{stderr}");
    }

    let repo_path = no_mistakes::invocation::RepoPath::parse("./src\\app/route.ts").unwrap();
    assert_eq!(repo_path.as_str(), "src/app/route.ts");
    assert_eq!(
        no_mistakes::invocation::RepoPath::from_os_path(
            std::path::Path::new("/repo"),
            &repo_path.to_os_path(std::path::Path::new("/repo")),
        )
        .unwrap(),
        repo_path
    );
}
