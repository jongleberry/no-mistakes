mod planning;
use super::ecosystem::{NugetLockValidationError, TomlKind};
use super::{bun, ecosystem, npm, pnpm, yarn, PackageManager, ResolvedPackage};
use crate::swift_resolved::SwiftResolvedDiagnostic;
pub use planning::{planning_packages, ComposerAutoloadKind};

#[derive(Debug)]
pub struct LockfileValidationError {
    pub kind: &'static str,
    pub description: &'static str,
}

pub fn validate_for_planning(
    manager: PackageManager,
    content: &str,
) -> Result<(), LockfileValidationError> {
    if content.trim().is_empty() {
        return Ok(());
    }
    match manager {
        PackageManager::Pnpm => validate_pnpm(content),
        PackageManager::Npm => validate_npm(content),
        PackageManager::Yarn => validate_yarn(content),
        PackageManager::Bun => validate_bun(content),
        _ => packages_for_diff(manager, content).map(drop),
    }
}

pub fn packages_for_optional_diff(
    manager: PackageManager,
    content: Option<&str>,
) -> Result<Vec<ResolvedPackage>, LockfileValidationError> {
    match content {
        Some(content) => packages_for_diff(manager, content),
        None => Ok(Vec::new()),
    }
}

/// Preserve npm-family diff behavior while checking ecosystem formats.
pub fn packages_for_diff(
    manager: PackageManager,
    content: &str,
) -> Result<Vec<ResolvedPackage>, LockfileValidationError> {
    match manager {
        PackageManager::Npm | PackageManager::Pnpm | PackageManager::Yarn | PackageManager::Bun => {
            Ok(super::parse_lockfile(manager, content))
        }
        PackageManager::Poetry => toml(
            TomlKind::Poetry,
            content,
            "lockfile-poetry-malformed",
            "malformed poetry.lock content",
        ),
        PackageManager::Uv => toml(
            TomlKind::Uv,
            content,
            "lockfile-uv-malformed",
            "malformed uv.lock content",
        ),
        PackageManager::Pipfile => checked(
            ecosystem::parse_pipfile_checked(content),
            "lockfile-pipfile-malformed",
            "malformed Pipfile.lock content",
        ),
        PackageManager::Go => checked(
            ecosystem::parse_gomod_checked(content),
            "lockfile-gomod-malformed",
            "malformed go.mod content",
        ),
        PackageManager::Cargo => toml(
            TomlKind::Cargo,
            content,
            "lockfile-cargo-malformed",
            "malformed Cargo.lock content",
        ),
        PackageManager::Gemfile => checked(
            ecosystem::parse_gemfile_checked(content),
            "lockfile-gemfile-malformed",
            "malformed Gemfile.lock content",
        ),
        PackageManager::Composer => checked(
            ecosystem::parse_composer_checked(content),
            "lockfile-composer-malformed",
            "malformed composer.lock content",
        ),
        PackageManager::Swift => validate_swift(content),
        PackageManager::Nuget => validate_nuget(content),
    }
}

fn checked<T, E>(
    result: Result<T, E>,
    kind: &'static str,
    description: &'static str,
) -> Result<T, LockfileValidationError> {
    result.map_err(|_| LockfileValidationError { kind, description })
}

fn toml(
    kind: TomlKind,
    content: &str,
    error_kind: &'static str,
    description: &'static str,
) -> Result<Vec<ResolvedPackage>, LockfileValidationError> {
    checked(
        ecosystem::parse_toml_checked(kind, content),
        error_kind,
        description,
    )
}

fn validate_pnpm(content: &str) -> Result<(), LockfileValidationError> {
    match pnpm::parse_checked(content) {
        Ok(_) => Ok(()),
        Err(pnpm::PnpmValidationError::Malformed) => Err(LockfileValidationError {
            kind: "lockfile-pnpm-malformed",
            description: "malformed pnpm YAML",
        }),
        Err(pnpm::PnpmValidationError::UnsupportedSchema) => Err(LockfileValidationError {
            kind: "lockfile-pnpm-unsupported-schema",
            description: "unsupported pnpm lockfile schema",
        }),
        Err(pnpm::PnpmValidationError::NotEnvPrefix) => Err(LockfileValidationError {
            kind: "lockfile-pnpm-non-env-document",
            description: "a non-env document before the project lockfile",
        }),
    }
}

fn validate_npm(content: &str) -> Result<(), LockfileValidationError> {
    match npm::parse_checked(content) {
        Ok(_) => Ok(()),
        Err(npm::NpmValidationError::UnsupportedVersion) => Err(LockfileValidationError {
            kind: "lockfile-npm-unsupported-version",
            description: "unsupported npm lockfile version",
        }),
        Err(npm::NpmValidationError::Malformed(_)) => Err(LockfileValidationError {
            kind: "lockfile-npm-malformed",
            description: "malformed npm JSON",
        }),
    }
}

fn validate_yarn(content: &str) -> Result<(), LockfileValidationError> {
    match yarn::parse_checked(content) {
        Ok(_) => Ok(()),
        Err(yarn::YarnValidationError::Malformed) => Err(LockfileValidationError {
            kind: "lockfile-yarn-malformed",
            description: "malformed yarn lockfile content",
        }),
    }
}

fn validate_bun(content: &str) -> Result<(), LockfileValidationError> {
    match bun::parse_checked(content) {
        Ok(_) => Ok(()),
        Err(bun::BunValidationError::Malformed) => Err(LockfileValidationError {
            kind: "lockfile-bun-malformed",
            description: "malformed bun lockfile content",
        }),
    }
}

fn validate_swift(content: &str) -> Result<Vec<ResolvedPackage>, LockfileValidationError> {
    ecosystem::parse_swift_checked(content).map_err(|error| match error {
        SwiftResolvedDiagnostic::Malformed => LockfileValidationError {
            kind: "lockfile-swift-malformed",
            description: "malformed Package.resolved content",
        },
        SwiftResolvedDiagnostic::UnsupportedSchema => LockfileValidationError {
            kind: "lockfile-swift-unsupported-schema",
            description: "unsupported Package.resolved schema",
        },
    })
}

fn validate_nuget(content: &str) -> Result<Vec<ResolvedPackage>, LockfileValidationError> {
    ecosystem::parse_nuget_checked(content).map_err(|error| match error {
        NugetLockValidationError::Malformed => LockfileValidationError {
            kind: "lockfile-nuget-malformed",
            description: "malformed packages.lock.json content",
        },
        NugetLockValidationError::UnsupportedSchema => LockfileValidationError {
            kind: "lockfile-nuget-unsupported-schema",
            description: "unsupported packages.lock.json schema",
        },
    })
}

#[cfg(test)]
#[path = "validate_tests.rs"]
mod boundary_tests;

#[cfg(test)]
mod tests;
