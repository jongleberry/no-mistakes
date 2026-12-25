pub(super) fn package_name_from_lock_key(key: &str) -> Option<&str> {
    let normalized = key.strip_prefix('/').unwrap_or(key);
    if let Some(rest) = normalized.strip_prefix('@') {
        let slash = rest.find('/')?;
        let version_at = rest[slash + 1..].find('@')?;
        Some(&normalized[..=(slash + 1 + version_at)])
    } else {
        let version_at = normalized.find('@')?;
        Some(&normalized[..version_at])
    }
}

/// A dependency spec or lockfile version that names a folder or file on disk,
/// so no registry download is involved.
pub fn is_local_spec(spec: &str) -> bool {
    ["workspace:", "link:", "file:"]
        .iter()
        .any(|protocol| spec.starts_with(protocol))
}

/// The package name of a `name@version` lockfile key, and whether that version
/// is local.
pub fn lock_key_origin(key: &str) -> Option<(&str, bool)> {
    let name = package_name_from_lock_key(key)?;
    let normalized = key.strip_prefix('/').unwrap_or(key);
    Some((name, is_local_spec(&normalized[name.len() + 1..])))
}

pub(super) fn lock_key_matches_selector(key: &str, selector: &str) -> bool {
    let normalized = key.strip_prefix('/').unwrap_or(key);
    normalized == selector
        || normalized.starts_with(&format!("{selector}("))
        || normalized.starts_with(&format!("{selector}_"))
}
