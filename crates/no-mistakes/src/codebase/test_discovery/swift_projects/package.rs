use super::TestProjectPolicy;
use no_mistakes_rule_kernel::paths::without_dot_slash;

pub(super) fn swift_package_for_policy(
    project_name: &str,
    policy: &TestProjectPolicy,
    packages: &[String],
) -> Option<String> {
    let normalized_project =
        crate::config::v2::schema::SwiftConfig::normalize_package_key(project_name);
    let mut best: Option<String> = None;
    for package in packages {
        let package = crate::config::v2::schema::SwiftConfig::normalize_package_key(package);
        if !package_matches_policy(&normalized_project, policy, &package) {
            continue;
        }
        if best
            .as_ref()
            .is_none_or(|current| package_depth(&package) > package_depth(current))
        {
            best = Some(package);
        }
    }
    best.or_else(|| {
        packages
            .first()
            .map(|package| crate::config::v2::schema::SwiftConfig::normalize_package_key(package))
    })
}

/// `clients/core` must not own `clients/core-extra/...`. A longer declared
/// package wins when several boundaries match.
fn package_matches_policy(project_name: &str, policy: &TestProjectPolicy, package: &str) -> bool {
    project_name == package
        || policy
            .include
            .iter()
            .any(|glob| glob_matches_package(glob, package))
}

fn glob_matches_package(glob: &str, package: &str) -> bool {
    // Root packages also own unprefixed globs.
    if package.is_empty() {
        return true;
    }
    // `./` is what names a package declared as `.`: without it the tests
    // would also run from the first package.
    let (glob, package) = if package == "." {
        (glob, package)
    } else {
        (without_dot_slash(glob), without_dot_slash(package))
    };
    glob.strip_prefix(package)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// How specific a matching package is. A leading `./` adds nothing, and `.` is
/// the root, so it loses to every folder below it.
fn package_depth(package: &str) -> usize {
    if package == "." {
        0
    } else {
        without_dot_slash(package).len()
    }
}
