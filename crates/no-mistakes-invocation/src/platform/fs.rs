//! OS-specific filesystem primitives: atomic no-replace rename, planning locks, and executable mode.

use std::fs::File;
use std::io;
use std::path::Path;

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

/// Atomically rename `from` to `to` without replacing an existing destination.
/// Returns `Ok(false)` when `to` already exists.
pub fn rename_no_replace(from: &Path, to: &Path) -> io::Result<bool> {
    #[cfg(unix)]
    {
        unix::rename_no_replace(from, to)
    }
    #[cfg(windows)]
    {
        windows::rename_no_replace(from, to)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (from, to);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "atomic no-replace rename is unavailable on this platform",
        ))
    }
}

/// Acquire an exclusive non-blocking lock on a regular, non-linked planning artifact lock file.
pub fn acquire_planning_artifact_lock(path: &Path) -> io::Result<File> {
    #[cfg(unix)]
    {
        unix::acquire_planning_artifact_lock(path)
    }
    #[cfg(windows)]
    {
        windows::acquire_planning_artifact_lock(path)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = path;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "planning artifact locks are unavailable on this platform",
        ))
    }
}

/// Release a previously acquired planning artifact lock.
pub fn unlock_planning_artifact_lock(file: &File) -> io::Result<()> {
    #[cfg(unix)]
    {
        unix::unlock_planning_artifact_lock(file)
    }
    #[cfg(windows)]
    {
        windows::unlock_planning_artifact_lock(file)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = file;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "planning artifact locks are unavailable on this platform",
        ))
    }
}

/// Return whether `path` exists with any Unix executable bit set (`false` on non-Unix hosts).
pub fn is_executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        unix::is_executable(path)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        false
    }
}

#[cfg(test)]
mod tests;
