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
    RUNNER_PROPERTIES.iter().any(|name| enabled(name))
        || package_references.iter().any(|package| {
            let lower = package.to_ascii_lowercase();
            lower == "microsoft.net.test.sdk"
                || lower == "microsoft.testing.platform"
                || lower.starts_with("microsoft.testing.platform.")
                || lower == "xunit"
                || lower.starts_with("xunit.")
                || lower == "tunit"
        })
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
    let one_of_many_frameworks_unchosen =
        value("TargetFramework").is_empty() && !value("TargetFrameworks").is_empty();
    (!enabled("RestoreSuccess") || one_of_many_frameworks_unchosen)
        && has_test_signals(enabled, package_references)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "test_project_tests.rs"]
mod tests;
