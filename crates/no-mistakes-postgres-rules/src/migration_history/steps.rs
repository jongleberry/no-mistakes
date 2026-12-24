//! Which files may belong to one migration, so that a rollback without a known mark or name
//! (see `rollbacks`) is not taken for a later step.

/// One file can hold a migration and its rollback. Two files of one folder are also one
/// migration when they share a version (`001_add.sql`, `001_remove.sql`). Files of two folders
/// are one when they share a name and neither folder has a version (`deploy/users.sql`,
/// `backout/users.sql`).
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

/// The leading number of a file name, with every part of one such as `2026-01-31-1`. A date
/// alone is no version: two migrations can be written on one day.
fn version(name: &str) -> Option<&str> {
    let is_version = |c: char| c.is_ascii_digit() || matches!(c, '-' | '_' | '.');
    let end = name.find(|c| !is_version(c)).unwrap_or(name.len());
    let version = name[..end].trim_matches(|c: char| !c.is_ascii_digit());
    (!version.is_empty() && !is_date(version)).then_some(version)
}

fn is_date(version: &str) -> bool {
    let digits: String = version.chars().filter(char::is_ascii_digit).collect();
    let within = |part: Option<&str>, from: &str, to: &str| {
        part.is_some_and(|part| (from..=to).contains(&part))
    };
    digits.len() == 8
        && within(digits.get(..4), "1900", "2099")
        && within(digits.get(4..6), "01", "12")
        && within(digits.get(6..), "01", "31")
}

fn versioned(folder: &str) -> bool {
    let last = folder.rsplit('/').next().unwrap_or_default();
    last.contains(|c: char| c.is_ascii_digit())
}
