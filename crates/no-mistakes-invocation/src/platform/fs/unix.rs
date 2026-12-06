use std::fs::{symlink_metadata, File, Metadata, OpenOptions, Permissions};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;

pub(super) fn acquire_planning_artifact_lock(path: &Path) -> io::Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .mode(0o600)
        .custom_flags(libc::O_CLOEXEC | libc::O_NOFOLLOW)
        .open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.nlink() != 1 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "planning artifact lock must be a regular file with one link",
        ));
    }
    file.set_permissions(Permissions::from_mode(0o600))?;
    // SAFETY: flock only borrows this live descriptor; the File retains it until release.
    flock_impl(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB).map_err(map_advisory_lock_error)?;
    let path_metadata = symlink_metadata(path)?;
    validate_planning_artifact_lock_identity(&metadata, &path_metadata)?;
    Ok(file)
}

pub(super) fn map_advisory_lock_error(error: io::Error) -> io::Error {
    if error.kind() == io::ErrorKind::WouldBlock {
        io::Error::new(io::ErrorKind::WouldBlock, "planning artifact lock is busy")
    } else {
        error
    }
}

pub(super) fn validate_planning_artifact_lock_identity(
    opened: &Metadata,
    path: &Metadata,
) -> io::Result<()> {
    if !path.is_file()
        || path.nlink() != 1
        || path.dev() != opened.dev()
        || path.ino() != opened.ino()
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "planning artifact lock changed during acquisition",
        ));
    }
    Ok(())
}

pub(super) fn unlock_planning_artifact_lock(file: &File) -> io::Result<()> {
    // SAFETY: flock only borrows this live descriptor.
    flock_impl(file.as_raw_fd(), libc::LOCK_UN)
}

pub(super) fn flock_impl(
    file_descriptor: std::os::fd::RawFd,
    operation: libc::c_int,
) -> io::Result<()> {
    // SAFETY: callers provide a descriptor and an operation accepted by flock.
    if unsafe { libc::flock(file_descriptor, operation) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

pub(super) fn is_executable(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|meta| meta.permissions().mode() & 0o111 != 0)
}

#[cfg(target_os = "linux")]
pub(super) fn rename_no_replace(from: &Path, to: &Path) -> io::Result<bool> {
    use std::os::unix::ffi::OsStrExt;

    let from = std::ffi::CString::new(from.as_os_str().as_bytes())?;
    let to = std::ffi::CString::new(to.as_os_str().as_bytes())?;
    // SAFETY: both C strings remain live for the syscall and use AT_FDCWD paths.
    let result = unsafe {
        libc::syscall(
            libc::SYS_renameat2,
            libc::AT_FDCWD,
            from.as_ptr(),
            libc::AT_FDCWD,
            to.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if result == 0 {
        Ok(true)
    } else if io::Error::last_os_error().kind() == io::ErrorKind::AlreadyExists {
        Ok(false)
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(target_os = "macos")]
pub(super) fn rename_no_replace(from: &Path, to: &Path) -> io::Result<bool> {
    use std::os::unix::ffi::OsStrExt;

    unsafe extern "C" {
        fn renamex_np(
            from: *const libc::c_char,
            to: *const libc::c_char,
            flags: u32,
        ) -> libc::c_int;
    }
    const RENAME_EXCL: u32 = 0x0000_0004;
    let from = std::ffi::CString::new(from.as_os_str().as_bytes())?;
    let to = std::ffi::CString::new(to.as_os_str().as_bytes())?;
    // SAFETY: both C strings remain live for the duration of renamex_np.
    let result = unsafe { renamex_np(from.as_ptr(), to.as_ptr(), RENAME_EXCL) };
    if result == 0 {
        Ok(true)
    } else if io::Error::last_os_error().kind() == io::ErrorKind::AlreadyExists {
        Ok(false)
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(super) fn rename_no_replace(_from: &Path, _to: &Path) -> io::Result<bool> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "atomic no-replace rename is unavailable on this platform",
    ))
}
