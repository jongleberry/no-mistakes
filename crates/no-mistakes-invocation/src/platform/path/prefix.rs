//! Byte-oriented component prefix matching for normalized and ordinary slash paths.

use std::path::Path;

/// Bytes of a path whose components are ordinary names between single slashes.
///
/// Unix callers can scan these components without `Path::components`; other
/// hosts and paths needing normalization return `None`.
pub fn plain_os_path_bytes(path: &Path) -> Option<&[u8]> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let bytes = path.as_os_str().as_bytes();
        return super::is_plain_slash_path(bytes).then_some(bytes);
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        None
    }
}

/// Component-aware `Path::strip_prefix`, with a byte fast path for normalized slash paths.
pub fn strip_os_path_prefix<'a>(path: &'a Path, prefix: &Path) -> Option<&'a Path> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let path_bytes = path.as_os_str().as_bytes();
        let prefix_bytes = prefix.as_os_str().as_bytes();
        if super::is_plain_slash_path(path_bytes) && super::is_plain_slash_path(prefix_bytes) {
            if path_bytes == prefix_bytes {
                return Some(Path::new(""));
            }
            if path_bytes.len() > prefix_bytes.len()
                && path_bytes.starts_with(prefix_bytes)
                && path_bytes[prefix_bytes.len()] == b'/'
            {
                return Some(Path::new(std::ffi::OsStr::from_bytes(
                    &path_bytes[prefix_bytes.len() + 1..],
                )));
            }
            return None;
        }
    }
    path.strip_prefix(prefix).ok()
}

/// Component-aware `Path::starts_with`, with a byte fast path for normalized slash paths.
pub fn os_path_starts_with(path: &Path, prefix: &Path) -> bool {
    strip_os_path_prefix(path, prefix).is_some()
}

/// Strip a prefix when both paths are already output by `normalize_os_path`.
///
/// This skips the defensive scan in `strip_os_path_prefix`; callers must keep
/// the normalized-input contract.
pub fn strip_normalized_os_path_prefix<'a>(path: &'a Path, prefix: &Path) -> Option<&'a Path> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let path_bytes = path.as_os_str().as_bytes();
        let prefix_bytes = prefix.as_os_str().as_bytes();
        if path_bytes == prefix_bytes {
            return Some(Path::new(""));
        }
        if prefix_bytes.is_empty() {
            return path.strip_prefix(prefix).ok();
        }
        if prefix_bytes == b"/" {
            return path_bytes
                .strip_prefix(b"/")
                .filter(|rest| !rest.is_empty())
                .map(|rest| Path::new(std::ffi::OsStr::from_bytes(rest)));
        }
        if path_bytes.len() > prefix_bytes.len()
            && path_bytes.starts_with(prefix_bytes)
            && path_bytes[prefix_bytes.len()] == b'/'
        {
            return Some(Path::new(std::ffi::OsStr::from_bytes(
                &path_bytes[prefix_bytes.len() + 1..],
            )));
        }
        return None;
    }
    #[cfg(not(unix))]
    path.strip_prefix(prefix).ok()
}

/// `Path::starts_with` for inputs already normalized by `normalize_os_path`.
pub fn normalized_os_path_starts_with(path: &Path, prefix: &Path) -> bool {
    strip_normalized_os_path_prefix(path, prefix).is_some()
}
