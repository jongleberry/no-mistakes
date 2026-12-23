//! Rebuild a path component by component to remove `.`, `..` and extra slashes.

use super::is_windows_host;
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

#[cfg(not(test))]
mod work;
#[cfg(test)]
#[path = "rebuild/test_counter.rs"]
pub(super) mod work;

pub(super) fn rebuild_normal_path(path: &Path) -> PathBuf {
    work::record_rebuild();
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

fn push_without_prefix_reset(path: &mut PathBuf, component: &OsStr) {
    push_without_prefix_reset_with_windows_syntax(path, component, is_windows_host());
}

pub(super) fn push_without_prefix_reset_with_windows_syntax(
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

pub(super) fn is_windows_drive_prefixed(component: &OsStr) -> bool {
    let bytes = component.as_encoded_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

pub(super) fn append_component_lexically(path: &mut PathBuf, component: &OsStr) {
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
