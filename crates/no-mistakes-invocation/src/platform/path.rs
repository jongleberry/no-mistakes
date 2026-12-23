//! OS-specific path encoding, verbatim prefix stripping, and separator conversion.

use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

/// Decode raw OS bytes from Git output into a `PathBuf`, preserving non-UTF-8 bytes on Unix.
#[cfg(unix)]
pub fn path_from_os_bytes_lossy(bytes: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStringExt;
    std::ffi::OsString::from_vec(bytes.to_vec()).into()
}

/// Decode raw OS bytes from Git output into a `PathBuf`, preserving non-UTF-8 bytes on Unix.
#[cfg(not(unix))]
pub fn path_from_os_bytes_lossy(bytes: &[u8]) -> PathBuf {
    String::from_utf8_lossy(bytes).into_owned().into()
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
pub fn os_path_to_slash_string(path: &Path) -> String {
    let value = path.to_string_lossy();
    #[cfg(windows)]
    {
        value.replace('\\', "/")
    }
    #[cfg(not(windows))]
    {
        value.into_owned()
    }
}

/// Resolve `.` and `..` components without touching the filesystem or reinterpreting
/// an interior component as a Windows drive prefix.
pub fn normalize_os_path(path: &Path) -> PathBuf {
    // Inventory paths are already normal, and rebuilding one costs far more.
    if !is_windows_host() && is_plain_slash_path(path.as_os_str().as_encoded_bytes()) {
        return path.to_path_buf();
    }
    let mut normalized = PathBuf::with_capacity(path.as_os_str().len());
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(
                    normalized.components().next_back(),
                    Some(Component::Normal(_))
                ) {
                    normalized.pop();
                    let mut components = normalized.components();
                    if matches!(components.next(), Some(Component::CurDir))
                        && components.next().is_none()
                    {
                        normalized.clear();
                    }
                } else {
                    push_without_prefix_reset(&mut normalized, component.as_os_str());
                }
            }
            Component::Prefix(_) | Component::RootDir => {
                normalized.push(component.as_os_str());
            }
            Component::Normal(name) => push_without_prefix_reset(&mut normalized, name),
        }
    }
    normalized
}

/// Whether every component is an ordinary name between single slashes.
fn is_plain_slash_path(path: &[u8]) -> bool {
    path.strip_prefix(b"/")
        .unwrap_or(path)
        .split(|byte| *byte == b'/')
        .all(|name| !matches!(name, b"" | b"." | b".."))
}

fn push_without_prefix_reset(path: &mut PathBuf, component: &OsStr) {
    push_without_prefix_reset_with_windows_syntax(path, component, is_windows_host());
}

fn push_without_prefix_reset_with_windows_syntax(
    path: &mut PathBuf,
    component: &OsStr,
    windows: bool,
) {
    if windows && is_windows_drive_prefixed(component) {
        append_component_lexically(path, component);
    } else {
        path.push(component);
    }
}

fn is_windows_drive_prefixed(component: &OsStr) -> bool {
    let bytes = component.as_encoded_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn append_component_lexically(path: &mut PathBuf, component: &OsStr) {
    let mut value = path.as_os_str().to_os_string();
    if value.is_empty() {
        value.push(".");
        value.push(std::path::MAIN_SEPARATOR_STR);
    } else if !ends_with_separator(&value) && !is_bare_drive_prefix(path) {
        value.push(std::path::MAIN_SEPARATOR_STR);
    }
    value.push(component);
    *path = PathBuf::from(value);
}

fn is_bare_drive_prefix(path: &Path) -> bool {
    let mut components = path.components();
    matches!(components.next(), Some(Component::Prefix(_))) && components.next().is_none()
}

fn ends_with_separator(value: &OsStr) -> bool {
    value
        .as_encoded_bytes()
        .last()
        .is_some_and(|byte| matches!(*byte, b'/' | b'\\'))
}

/// Normalize a visible path when OS separators or `.`/`..` components require it.
#[cfg(windows)]
pub fn normalize_visible_os_path(path: &Path, normalize: impl FnOnce(&Path) -> PathBuf) -> PathBuf {
    normalize(path)
}

/// Normalize a visible path when OS separators or `.`/`..` components require it.
#[cfg(not(windows))]
pub fn normalize_visible_os_path(path: &Path, normalize: impl FnOnce(&Path) -> PathBuf) -> PathBuf {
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

#[cfg(test)]
mod tests;
