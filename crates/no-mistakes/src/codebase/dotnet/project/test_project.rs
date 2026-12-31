use super::super::project_items::property;
use super::super::project_static::project_file_enables;
use super::DotnetProjectFacts;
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
    RUNNER_PROPERTIES.iter().any(|name| enabled(name)) || has_test_package(package_references)
}

fn has_test_package(package_references: &BTreeSet<String>) -> bool {
    has_per_framework_package(package_references)
        || any_package(package_references, |package| {
            package == "microsoft.net.test.sdk"
                || package == "microsoft.testing.platform"
                || package.starts_with("microsoft.testing.platform.")
                || package == "xunit"
                || package.starts_with("xunit.")
        })
}

// The packages that still count when a restored project is evaluated without one
// of its frameworks: they set `IsTestProject` only in the build files of one
// framework.
fn has_per_framework_package(package_references: &BTreeSet<String>) -> bool {
    any_package(package_references, |package| {
        package == "tunit" || package == "mstest"
    })
}

fn any_package(package_references: &BTreeSet<String>, matches: impl Fn(&str) -> bool) -> bool {
    package_references
        .iter()
        .any(|package| matches(&package.to_ascii_lowercase()))
}

/// Judges an evaluated project from its properties and package references.
pub(super) fn apply_evaluation(
    properties: Option<&serde_json::Value>,
    facts: &mut DotnetProjectFacts,
) {
    let value = |name: &str| property(properties, name).unwrap_or_default();
    let enabled = |name: &str| value(name).eq_ignore_ascii_case("true");
    facts.without_framework =
        value("TargetFramework").is_empty() && !value("TargetFrameworks").is_empty();
    if !value("IsTestProject").is_empty() {
        facts.is_test = enabled("IsTestProject");
        return;
    }
    // Test packages set `IsTestProject` in their build files. MSBuild imports
    // those only after a restore, and some only for one target framework. When
    // they were imported, an empty value means "not a test project".
    let restored = enabled("RestoreSuccess");
    if restored && !facts.without_framework {
        return;
    }
    let packages = &facts.package_references;
    let counts_alone = if restored {
        has_per_framework_package(packages)
    } else {
        has_test_package(packages)
    };
    // `Directory.Build.props` often gives a runner property to every project, so
    // one needs a test package beside it, or the project file has to set it.
    let runners: Vec<&'static str> = RUNNER_PROPERTIES
        .iter()
        .copied()
        .filter(|name| enabled(name))
        .collect();
    let with_package = !runners.is_empty()
        && (has_test_package(packages)
            || any_package(packages, |package| {
                matches!(
                    package,
                    "nunit" | "nunit3testadapter" | "mstest.testframework"
                )
            }));
    facts.is_test = counts_alone || with_package;
    if !facts.is_test {
        facts.runner_properties_to_confirm = runners;
    }
}

/// Counts the runner properties that the project file itself sets.
pub(super) fn apply_project_file(facts: &mut DotnetProjectFacts, source: &str) {
    facts.is_test |= facts
        .runner_properties_to_confirm
        .iter()
        .any(|property| project_file_enables(source, property));
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "test_project_tests.rs"]
mod tests;
