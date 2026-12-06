use super::{
    rename_no_replace_impl, AcquirePlanningArtifactLockTask, ReleasePlanningArtifactLockTask,
    RenameNoReplaceTask,
};
use napi::{Env, Task};

#[cfg(any(unix, windows))]
use super::{acquire_planning_artifact_lock_impl, unlock_planning_artifact_lock_impl};

#[cfg(unix)]
use super::{flock_impl, map_advisory_lock_error, validate_planning_artifact_lock_identity};

#[test]
fn does_not_replace_an_existing_destination() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("source");
    let destination = directory.path().join("destination");
    std::fs::create_dir(&source).unwrap();
    std::fs::create_dir(&destination).unwrap();

    assert!(!rename_no_replace_impl(&source, &destination).unwrap());
    assert!(source.is_dir());
    assert!(destination.is_dir());

    std::fs::remove_dir(&destination).unwrap();
    assert!(rename_no_replace_impl(&source, &destination).unwrap());
    assert!(!source.exists());
    assert!(destination.is_dir());
}

#[test]
fn reports_an_underlying_rename_error() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("missing-source");
    let destination = directory.path().join("destination");

    let error = rename_no_replace_impl(&source, &destination).unwrap_err();

    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    assert!(!destination.exists());
}

#[cfg(any(unix, windows))]
#[test]
fn reports_busy_when_another_holder_owns_the_lock() {
    let directory = tempfile::tempdir().unwrap();
    let lock_path = directory.path().join("artifact.lock");
    let first = acquire_planning_artifact_lock_impl(&lock_path).unwrap();
    let busy = acquire_planning_artifact_lock_impl(&lock_path).unwrap_err();
    assert_eq!(busy.kind(), std::io::ErrorKind::WouldBlock);
    assert!(busy.to_string().contains("planning artifact lock is busy"));
    unlock_planning_artifact_lock_impl(&first).unwrap();
    drop(first);
    let second = acquire_planning_artifact_lock_impl(&lock_path).unwrap();
    unlock_planning_artifact_lock_impl(&second).unwrap();
    drop(second);

    let metadata = std::fs::metadata(lock_path).unwrap();
    assert!(metadata.is_file());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
    }
}

#[cfg(windows)]
#[test]
fn rejects_hardlinked_lock_paths() {
    let directory = tempfile::tempdir().unwrap();
    let victim = directory.path().join("victim");
    let hardlink_path = directory.path().join("hardlink.lock");
    std::fs::write(&victim, "protected").unwrap();
    std::fs::hard_link(&victim, &hardlink_path).unwrap();

    assert_eq!(
        acquire_planning_artifact_lock_impl(&hardlink_path)
            .unwrap_err()
            .kind(),
        std::io::ErrorKind::InvalidData
    );
    assert_eq!(std::fs::read_to_string(victim).unwrap(), "protected");
}

#[cfg(unix)]
#[test]
fn maps_nonblocking_lock_errors() {
    let busy = map_advisory_lock_error(std::io::Error::new(
        std::io::ErrorKind::WouldBlock,
        "Resource temporarily unavailable",
    ));
    assert_eq!(busy.kind(), std::io::ErrorKind::WouldBlock);
    assert!(busy.to_string().contains("planning artifact lock is busy"));
    let other = map_advisory_lock_error(std::io::Error::new(
        std::io::ErrorKind::PermissionDenied,
        "permission denied",
    ));
    assert_eq!(other.to_string(), "permission denied");
}

#[cfg(unix)]
#[test]
fn reports_lock_syscall_and_identity_errors() {
    let directory = tempfile::tempdir().unwrap();
    let first = directory.path().join("first");
    let second = directory.path().join("second");
    std::fs::write(&first, "first").unwrap();
    std::fs::write(&second, "second").unwrap();

    assert!(flock_impl(-1, libc::LOCK_EX).is_err());
    assert_eq!(
        validate_planning_artifact_lock_identity(
            &std::fs::metadata(first).unwrap(),
            &std::fs::metadata(second).unwrap(),
        )
        .unwrap_err()
        .kind(),
        std::io::ErrorKind::InvalidData
    );
}

#[cfg(unix)]
#[test]
fn rejects_linked_lock_paths() {
    use std::os::unix::fs::symlink;

    let directory = tempfile::tempdir().unwrap();
    let victim = directory.path().join("victim");
    let symlink_path = directory.path().join("symlink.lock");
    let hardlink_path = directory.path().join("hardlink.lock");
    std::fs::write(&victim, "protected").unwrap();
    symlink(&victim, &symlink_path).unwrap();
    std::fs::hard_link(&victim, &hardlink_path).unwrap();

    assert!(acquire_planning_artifact_lock_impl(&symlink_path).is_err());
    assert_eq!(
        acquire_planning_artifact_lock_impl(&hardlink_path)
            .unwrap_err()
            .kind(),
        std::io::ErrorKind::InvalidData
    );
    assert_eq!(std::fs::read_to_string(victim).unwrap(), "protected");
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

    #[cfg(any(unix, windows))]
    {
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
    }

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
