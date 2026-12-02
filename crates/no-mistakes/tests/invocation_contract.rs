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
}
