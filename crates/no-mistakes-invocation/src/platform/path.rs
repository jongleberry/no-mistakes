//! OS-specific path encoding, verbatim prefix stripping, and separator conversion.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

/// Decode raw OS bytes from Git output into a `PathBuf`, preserving non-UTF-8 bytes on Unix.
#[cfg(unix)]
pub fn path_from_os_bytes_lossy(bytes: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStringExt;
    std::ffi::OsString::from_vec(bytes.to_vec()).into()
}

/// Decode raw OS bytes from Git output into a `PathBuf` with native separators.
///
/// Git prints `/` on Windows too. Inventories are searched by exact bytes, so a
/// path that keeps `/` never matches the same path built by a resolver.
#[cfg(not(unix))]
pub fn path_from_os_bytes_lossy(bytes: &[u8]) -> PathBuf {
    normalize_os_path(Path::new(String::from_utf8_lossy(bytes).as_ref()))
}

/// Decode raw OS bytes from a Git index entry into a `PathBuf`, rejecting invalid UTF-8 on non-Unix.
#[cfg(unix)]
pub fn path_from_os_bytes_strict(bytes: &[u8]) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    Some(PathBuf::from(std::ffi::OsStr::from_bytes(bytes)))
}

/// Decode raw OS bytes from a Git index entry into a `PathBuf`, rejecting invalid UTF-8 on non-Unix.
#[cfg(not(unix))]
pub fn path_from_os_bytes_strict(bytes: &[u8]) -> Option<PathBuf> {
    std::str::from_utf8(bytes).ok().map(PathBuf::from)
}

/// Strip Windows verbatim prefixes (`\\?\C:\`, `\\?\UNC\...`) so canonicalized and logical paths compare.
#[cfg(not(windows))]
pub fn strip_verbatim_os_prefix(path: &Path) -> PathBuf {
    path.to_path_buf()
}

/// Strip Windows verbatim prefixes (`\\?\C:\`, `\\?\UNC\...`) so canonicalized and logical paths compare.
#[cfg(windows)]
pub fn strip_verbatim_os_prefix(path: &Path) -> PathBuf {
    use std::path::{Component, Prefix};
    let mut components = path.components();
    let Some(Component::Prefix(prefix)) = components.next() else {
        return path.to_path_buf();
    };
    let mut output = match prefix.kind() {
        Prefix::VerbatimDisk(drive) => PathBuf::from(format!("{}:", char::from(drive))),
        Prefix::VerbatimUNC(server, share) => {
            let mut unc = PathBuf::from(r"\\");
            unc.push(server);
            unc.push(share);
            unc
        }
        _ => return path.to_path_buf(),
    };
    output.extend(components.map(|component| component.as_os_str()));
    output
}

/// Convert an OS path into a `/` string, rewriting native Windows `\` separators.
pub fn os_path_to_slash_cow(path: &Path) -> Cow<'_, str> {
    let value = path.to_string_lossy();
    #[cfg(windows)]
    if value.contains('\\') {
        return Cow::Owned(value.replace('\\', "/"));
    }
    value
}

/// Convert an OS path into a `/` string, rewriting native Windows `\` separators.
pub fn os_path_to_slash_string(path: &Path) -> String {
    os_path_to_slash_cow(path).into_owned()
}

/// Resolve `.` and `..` components without touching the filesystem or reinterpreting
/// an interior component as a Windows drive prefix.
pub fn normalize_os_path(path: &Path) -> PathBuf {
    normalize_os_path_cow(path).into_owned()
}

/// Borrow an already-normal slash path instead of copying it.
pub fn normalize_os_path_cow(path: &Path) -> Cow<'_, Path> {
    // Inventory paths are already normal, and rebuilding one costs far more.
    if !is_windows_host() && is_plain_slash_path(path.as_os_str().as_encoded_bytes()) {
        return Cow::Borrowed(path);
    }
    Cow::Owned(rebuild::rebuild_normal_path(path))
}

/// Whether every component is an ordinary name between single slashes.
fn is_plain_slash_path(path: &[u8]) -> bool {
    let path = path.strip_prefix(b"/").unwrap_or(path);
    !path.is_empty()
        && path
            .split(|byte| *byte == b'/')
            .all(|name| !matches!(name, b"" | b"." | b".."))
}

/// Bytes of a path whose components are ordinary names between single slashes.
///
/// Unix callers can scan these components without `Path::components`; other
/// hosts and paths needing normalization return `None`.
pub fn plain_os_path_bytes(path: &Path) -> Option<&[u8]> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let bytes = path.as_os_str().as_bytes();
        return is_plain_slash_path(bytes).then_some(bytes);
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
        if is_plain_slash_path(path_bytes) && is_plain_slash_path(prefix_bytes) {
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

/// Normalize a visible path when OS separators or `.`/`..` components require it.
#[cfg(windows)]
pub fn normalize_visible_os_path(path: &Path, normalize: impl FnOnce(&Path) -> PathBuf) -> PathBuf {
    normalize(path)
}

/// Normalize a visible path when OS separators or `.`/`..` components require it.
#[cfg(not(windows))]
pub fn normalize_visible_os_path(path: &Path, normalize: impl FnOnce(&Path) -> PathBuf) -> PathBuf {
    if plain_os_path_bytes(path).is_some() {
        return path.to_path_buf();
    }
    if path.components().any(|component| {
        matches!(
            component,
            std::path::Component::CurDir | std::path::Component::ParentDir
        )
    }) {
        normalize(path)
    } else {
        path.to_path_buf()
    }
}

/// Return whether the current host target is Windows.
pub const fn is_windows_host() -> bool {
    cfg!(windows)
}

/// `symlink_metadata` success proves the requested component spelling.
///
/// Windows and macOS open a different case as the same file. `canonicalize`
/// is what returns that directory entry's spelling, so a prefix walk must not
/// reuse a parent there.
pub const fn metadata_proves_path_spelling() -> bool {
    cfg!(not(any(windows, target_os = "macos")))
}

pub mod canonical_prefix;
mod rebuild;

#[cfg(test)]
mod tests;
