pub use super::ecosystem::composer::ComposerAutoloadKind;
use super::{
    checked, ecosystem, packages_for_diff, validate_for_planning, LockfileValidationError,
    PackageManager, ResolvedPackage,
};

/// Validate and extract records together so large native locks are parsed once per revision.
pub fn planning_packages(
    manager: PackageManager,
    content: &str,
    namespace: impl FnMut(&str, ComposerAutoloadKind, &str),
) -> Result<Vec<ResolvedPackage>, LockfileValidationError> {
    if content.trim().is_empty() {
        return Ok(Vec::new());
    }
    match manager {
        PackageManager::Composer => checked(
            ecosystem::composer::parse_with_namespaces(content, namespace),
            "lockfile-composer-malformed",
            "malformed composer.lock content",
        ),
        PackageManager::Poetry | PackageManager::Uv => packages_for_diff(manager, content),
        _ => {
            validate_for_planning(manager, content)?;
            Ok(super::super::parse_lockfile(manager, content))
        }
    }
}
