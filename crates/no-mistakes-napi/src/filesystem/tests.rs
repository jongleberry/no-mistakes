use super::tasks::{cleanup_lock, next_available_token, register_lock};
use super::{
    acquire_planning_artifact_lock_impl, rename_no_replace_impl,
    unlock_planning_artifact_lock_impl, AcquirePlanningArtifactLockTask,
    ReleasePlanningArtifactLockTask, RenameNoReplaceTask,
};
use napi::{CleanupEnvHook, Env, Task};
use std::path::Path;
use std::sync::atomic::AtomicU32;

#[test]
fn filesystem_contract_delegates_no_replace_rename_and_planning_locks() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("source");
    let destination = directory.path().join("destination");
    std::fs::create_dir(&source).unwrap();
    std::fs::create_dir(&destination).unwrap();

    assert!(!rename_no_replace_impl(&source, &destination).unwrap());
    std::fs::remove_dir(&destination).unwrap();
    assert!(rename_no_replace_impl(&source, &destination).unwrap());
    assert!(destination.is_dir());

    let lock_path = directory.path().join("artifact.lock");
    let first = acquire_planning_artifact_lock_impl(&lock_path).unwrap();
    let busy = acquire_planning_artifact_lock_impl(&lock_path).unwrap_err();
    assert_eq!(busy.kind(), std::io::ErrorKind::WouldBlock);
    unlock_planning_artifact_lock_impl(&first).unwrap();
    drop(first);

    let second = acquire_planning_artifact_lock_impl(&lock_path).unwrap();
    unlock_planning_artifact_lock_impl(&second).unwrap();
}

#[test]
fn rename_no_replace_task_compute_renames_checks_existing_and_reports_errors() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("source");
    let destination = directory.path().join("destination");
    std::fs::create_dir(&source).unwrap();
    std::fs::create_dir(&destination).unwrap();

    let mut existing = RenameNoReplaceTask::new(source.clone(), destination.clone());
    assert!(!existing.compute().unwrap());
    assert!(source.is_dir());

    std::fs::remove_dir(&destination).unwrap();
    let mut moved = RenameNoReplaceTask::new(source.clone(), destination.clone());
    let output = moved.compute().unwrap();
    assert!(output);
    // RenameNoReplaceTask::resolve returns the boolean result without touching Env.
    assert!(moved
        .resolve(Env::from_raw(std::ptr::null_mut()), output)
        .unwrap());
    assert!(!source.exists());
    assert!(destination.is_dir());

    let mut missing = RenameNoReplaceTask::new(
        directory.path().join("missing-source"),
        directory.path().join("unused-destination"),
    );
    let error = missing.compute().unwrap_err();
    assert!(!error.reason.is_empty());
}

#[test]
fn planning_artifact_lock_tasks_compute_reports_busy_missing_parent_and_unknown_token() {
    let directory = tempfile::tempdir().unwrap();

    let lock_path = directory.path().join("artifact.lock");
    let mut first = AcquirePlanningArtifactLockTask::new(lock_path.clone());
    let held = first.compute().unwrap();
    let mut second = AcquirePlanningArtifactLockTask::new(lock_path);
    let busy = second.compute().unwrap_err();
    assert!(
        busy.reason.contains("planning artifact lock is busy"),
        "{}",
        busy.reason
    );
    unlock_planning_artifact_lock_impl(&held).unwrap();
    drop(held);

    let missing_parent = directory
        .path()
        .join("missing-parent")
        .join("artifact.lock");
    let mut acquire_missing = AcquirePlanningArtifactLockTask::new(missing_parent);
    assert!(acquire_missing.compute().is_err());

    let mut release_unknown = ReleasePlanningArtifactLockTask::new(u32::MAX);
    let unknown = release_unknown.compute().unwrap_err();
    assert!(
        unknown.reason.contains("unknown planning artifact lock"),
        "{}",
        unknown.reason
    );
    assert!(release_unknown
        .resolve(Env::from_raw(std::ptr::null_mut()), ())
        .is_ok());
}

#[test]
fn planning_artifact_lock_token_lifecycle_registers_releases_and_cleans_up() {
    assert_eq!(
        next_available_token(&AtomicU32::new(0), |token| token == 1),
        2
    );

    let source =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/planning-artifact-lock");
    let directory = no_mistakes::test_support::materialize_saved_fixture(&source);
    let lock_path = directory.path().join("artifact.lock");

    let held = AcquirePlanningArtifactLockTask::new(lock_path.clone())
        .compute()
        .unwrap();
    // A child can retain the same open file description between fork and exec.
    let inherited = held.try_clone().unwrap();
    let hook_err = register_lock(held, |_| {
        Err::<Option<CleanupEnvHook<u32>>, _>(napi::Error::from_reason("hook failed"))
    })
    .unwrap_err();
    assert!(
        hook_err.reason.contains("hook failed"),
        "{}",
        hook_err.reason
    );

    let held = AcquirePlanningArtifactLockTask::new(lock_path.clone())
        .compute()
        .unwrap();
    drop(inherited);
    let token = register_lock(held, |_| Ok(None::<CleanupEnvHook<u32>>)).unwrap();
    assert_ne!(token, 0);

    let mut release = ReleasePlanningArtifactLockTask::new(token);
    release.compute().unwrap();
    release
        .resolve(Env::from_raw(std::ptr::null_mut()), ())
        .unwrap();

    let second_held = AcquirePlanningArtifactLockTask::new(lock_path.clone())
        .compute()
        .unwrap();
    let inherited = second_held.try_clone().unwrap();
    let cleanup_token = register_lock(second_held, |_| Ok(None::<CleanupEnvHook<u32>>)).unwrap();
    assert_ne!(cleanup_token, token);
    cleanup_lock(cleanup_token);
    let released = AcquirePlanningArtifactLockTask::new(lock_path)
        .compute()
        .unwrap();
    drop(inherited);
    unlock_planning_artifact_lock_impl(&released).unwrap();

    let unknown = ReleasePlanningArtifactLockTask::new(cleanup_token)
        .compute()
        .unwrap_err();
    assert!(
        unknown.reason.contains("unknown planning artifact lock"),
        "{}",
        unknown.reason
    );
}
