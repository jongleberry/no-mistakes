use super::property;
use std::collections::BTreeSet;

const RUNNER_PROPERTIES: &[&str] = &[
    "EnableMSTestRunner",
    "EnableNUnitRunner",
    "UseMicrosoftTestingPlatformRunner",
    "TestingPlatformDotnetTestSupport",
];

/// What a project declares that makes it a test project: a runner property that
/// is set to true, or a test package.
pub(in crate::codebase::dotnet) fn has_test_signals(
    enabled: impl Fn(&str) -> bool,
    package_references: &BTreeSet<String>,
) -> bool {
    has_per_framework_signals(enabled, package_references)
        || any_package(package_references, |package| {
            package == "microsoft.net.test.sdk"
                || package == "xunit"
                || package.starts_with("xunit.")
        })
}

// The signals that still count when a restored project is evaluated without one
// of its frameworks: these packages report nothing there. The other test
// packages set `IsTestProject` even then.
fn has_per_framework_signals(
    enabled: impl Fn(&str) -> bool,
    package_references: &BTreeSet<String>,
) -> bool {
    RUNNER_PROPERTIES.iter().any(|name| enabled(name))
        || any_package(package_references, |package| {
            package == "tunit"
                || package == "mstest"
                || package == "microsoft.testing.platform"
                || package.starts_with("microsoft.testing.platform.")
        })
}

fn any_package(package_references: &BTreeSet<String>, matches: impl Fn(&str) -> bool) -> bool {
    package_references
        .iter()
        .any(|package| matches(&package.to_ascii_lowercase()))
}

pub(super) fn evaluated(
    properties: Option<&serde_json::Value>,
    package_references: &BTreeSet<String>,
) -> bool {
    let value = |name: &str| property(properties, name).unwrap_or_default();
    let enabled = |name: &str| value(name).eq_ignore_ascii_case("true");
    if !value("IsTestProject").is_empty() {
        return enabled("IsTestProject");
    }
    // Test packages set `IsTestProject` in their build files. MSBuild imports
    // those only after a restore, and some only for one target framework. When
    // they were imported, an empty value means "not a test project".
    if !enabled("RestoreSuccess") {
        return has_test_signals(enabled, package_references);
    }
    value("TargetFramework").is_empty()
        && !value("TargetFrameworks").is_empty()
        && has_per_framework_signals(enabled, package_references)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "test_project_tests.rs"]
mod tests;
