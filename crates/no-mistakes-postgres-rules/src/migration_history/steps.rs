//! Which files belong to one migration, so that its rollback is not taken for a later step.

/// One file can hold a migration and its rollback (`-- migrate:down`). Two files are also one
/// migration when they share a version (`001.do.sql`, `001.undo.sql`) or, in folders without a
/// version, a name (`deploy/users.sql`, `revert/users.sql`).
pub(crate) fn same_migration(left: &str, right: &str) -> bool {
    if left == right {
        return true;
    }
    let (left_folder, left_name) = left.rsplit_once('/').unwrap_or(("", left));
    let (right_folder, right_name) = right.rsplit_once('/').unwrap_or(("", right));
    if left_folder == right_folder {
        return version(left_name).is_some() && version(left_name) == version(right_name);
    }
    left_name == right_name && !versioned(left_folder) && !versioned(right_folder)
}

/// The leading number of a file name, with every part of a date such as `2026-01-31`.
fn version(name: &str) -> Option<&str> {
    let is_version = |c: char| c.is_ascii_digit() || matches!(c, '-' | '_' | '.');
    let end = name.find(|c| !is_version(c)).unwrap_or(name.len());
    let version = name[..end].trim_matches(|c: char| !c.is_ascii_digit());
    (!version.is_empty()).then_some(version)
}

fn versioned(folder: &str) -> bool {
    let last = folder.rsplit('/').next().unwrap_or_default();
    last.contains(|c: char| c.is_ascii_digit())
}
