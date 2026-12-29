use anyhow::Result;
use std::collections::BTreeSet;

use super::super::schema::{SwiftConfig, XcodeContainerConfig};

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

pub(super) fn validate(swift: &SwiftConfig) -> Result<()> {
    if let Some(version) = swift.toolchain_version.as_deref() {
        no_mistakes_rule_kernel::config::swift::SwiftToolchainVersion::parse(version)
            .map_err(|message| anyhow::anyhow!(message))?;
    }
    validate_xcode(swift)?;
    let declared: BTreeSet<String> = swift
        .packages
        .iter()
        .map(|package| SwiftConfig::normalize_package_key(package))
        .chain(
            swift
                .xcode
                .projects
                .iter()
                .chain(&swift.xcode.workspaces)
                .map(|container| SwiftConfig::normalize_package_key(&container.path)),
        )
        .collect();
    let mut seen = BTreeSet::new();
    for (package, argv) in &swift.base_commands {
        let key = SwiftConfig::normalize_package_key(package);
        if key.is_empty() || !declared.contains(&key) {
            anyhow::bail!(
                "tests.swift.baseCommands.{package} is not a declared tests.swift.packages or tests.swift.xcode container entry; declare that package/container or remove the override"
            );
        }
        if !seen.insert(key.clone()) {
            anyhow::bail!(
                "tests.swift.baseCommands declares `{key}` more than once after trailing-slash normalization; keep one argv array"
            );
        }
        if argv.is_empty() {
            anyhow::bail!(
                "tests.swift.baseCommands.{package} must be a non-empty argv array such as [swift, test]"
            );
        }
        for (index, arg) in argv.iter().enumerate() {
            if arg.trim().is_empty() {
                anyhow::bail!(
                    "tests.swift.baseCommands.{package}[{index}] is empty; each element is one literal argument, not a shell string"
                );
            }
        }
    }
    Ok(())
}

fn validate_xcode(swift: &SwiftConfig) -> Result<()> {
    validate_containers(&swift.xcode.projects, "projects", ".xcodeproj")?;
    validate_containers(&swift.xcode.workspaces, "workspaces", ".xcworkspace")?;
    for (index, plan) in swift.xcode.test_plans.iter().enumerate() {
        let key = SwiftConfig::normalize_package_key(plan);
        if key.is_empty() || !key.ends_with(".xctestplan") {
            anyhow::bail!(
                "tests.swift.xcode.testPlans[{index}] (`{plan}`) must be a non-empty `.xctestplan` path"
            );
        }
    }
    Ok(())
}

fn validate_containers(
    containers: &[XcodeContainerConfig],
    field: &str,
    suffix: &str,
) -> Result<()> {
    for (index, container) in containers.iter().enumerate() {
        let key = SwiftConfig::normalize_package_key(&container.path);
        if key.is_empty() || !key.ends_with(suffix) {
            anyhow::bail!(
                "tests.swift.xcode.{field}[{index}].path (`{}`) must be a non-empty `{suffix}` path",
                container.path
            );
        }
        if container
            .scheme
            .as_deref()
            .is_some_and(|scheme| scheme.trim().is_empty())
        {
            anyhow::bail!("tests.swift.xcode.{field}[{index}].scheme must be non-empty when set");
        }
        if container
            .test_plan
            .as_deref()
            .is_some_and(|plan| plan.trim().is_empty())
        {
            anyhow::bail!("tests.swift.xcode.{field}[{index}].testPlan must be non-empty when set");
        }
    }
    Ok(())
}
