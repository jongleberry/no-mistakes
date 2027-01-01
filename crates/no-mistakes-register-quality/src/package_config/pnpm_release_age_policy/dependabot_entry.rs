//! Which Dependabot update entries the release-age policy is compared with.
use serde_yaml::Value as Yaml;

/// An npm entry that updates the repository root and may delay a release.
pub(super) fn is_compared(entry: &Yaml) -> bool {
    entry.get("package-ecosystem").and_then(Yaml::as_str) == Some("npm")
        && covers_root(entry)
        && !entry.get("open-pull-requests-limit").is_some_and(is_zero)
        && !delays_nothing(entry)
}

/// Dependabot falls back to `default-days` for each `semver-*-days` that is
/// not positive, so with 0 everywhere no update waits.
fn delays_nothing(entry: &Yaml) -> bool {
    let Some(cooldown) = entry.get("cooldown") else {
        return false;
    };
    cooldown.get("default-days").is_some_and(is_zero)
        && [
            "semver-major-days",
            "semver-minor-days",
            "semver-patch-days",
        ]
        .iter()
        .all(|key| cooldown.get(key).is_none_or(is_zero))
}

fn is_zero(value: &Yaml) -> bool {
    value.as_u64() == Some(0)
}

fn covers_root(entry: &Yaml) -> bool {
    if entry.get("directory").and_then(Yaml::as_str) == Some("/") {
        return true;
    }
    entry
        .get("directories")
        .and_then(Yaml::as_sequence)
        .is_some_and(|directories| {
            directories
                .iter()
                .filter_map(Yaml::as_str)
                .any(directory_covers_root)
        })
}

fn directory_covers_root(directory: &str) -> bool {
    if directory == "/" {
        return true;
    }
    if !directory
        .chars()
        .any(|character| matches!(character, '*' | '?' | '['))
    {
        return false;
    }
    let pattern = directory.strip_prefix('/').unwrap_or(directory);
    no_mistakes_rule_kernel::validate_options::repository_glob(pattern)
        .is_ok_and(|glob| glob.compile_matcher().is_match("."))
}
