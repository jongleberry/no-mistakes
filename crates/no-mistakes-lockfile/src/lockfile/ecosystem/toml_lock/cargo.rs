use super::super::super::{ResolutionKind, ResolvedPackage};
use super::cargo_identity::{cargo_version, git_query_fingerprint};
use super::TomlError;
use serde::Deserialize;
use std::num::NonZeroU32;

#[derive(Deserialize)]
#[serde(bound(deserialize = "T: Deserialize<'de>"))]
struct CargoLock<T = CargoPackage> {
    #[serde(default)]
    version: Option<NonZeroU32>,
    #[serde(default)]
    package: Vec<T>,
    #[serde(default)]
    root: Option<T>,
    #[serde(default)]
    metadata: toml::Table,
    #[serde(default)]
    patch: CargoPatchTable,
}

#[derive(Deserialize)]
struct CargoPackage {
    name: String,
    version: String,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    checksum: Option<String>,
}

/// Dependency references carry versions and sources when the name alone is ambiguous.
#[derive(Deserialize)]
pub struct CargoRecord {
    pub name: String,
    pub version: String,
    pub source: Option<String>,
    #[serde(default)]
    pub dependencies: Vec<String>,
}

pub struct CargoDependencies {
    /// Cargo omitted the format marker for both v1 and v2.
    pub version: Option<NonZeroU32>,
    pub records: Vec<CargoRecord>,
    pub unused_patches: Vec<CargoUnusedPatch>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct CargoPatchTable {
    unused: Vec<CargoUnusedPatch>,
}

#[derive(Deserialize)]
pub struct CargoUnusedPatch {
    pub name: String,
    pub version: String,
    pub source: Option<String>,
}

pub fn parse_cargo_dependencies(content: &str) -> Option<CargoDependencies> {
    let lock: CargoLock<CargoRecord> = toml::from_str(content).ok()?;
    let records: Vec<_> = lock.package.into_iter().chain(lock.root).collect();
    (!records.is_empty() && records.iter().all(|r| cargo_version(&r.version))).then_some(
        CargoDependencies {
            version: lock.version,
            records,
            unused_patches: unused_patches(lock.patch.unused),
        },
    )
}

fn unused_patches(patches: Vec<CargoUnusedPatch>) -> Vec<CargoUnusedPatch> {
    let mut patches: Vec<_> = patches
        .into_iter()
        .filter(|patch| cargo_version(&patch.version))
        .collect();
    patches.sort_by(|left, right| {
        left.name
            .cmp(&right.name)
            .then_with(|| left.version.cmp(&right.version))
    });
    patches
}

pub(super) fn parse(content: &str) -> Result<Vec<ResolvedPackage>, TomlError> {
    let lock: CargoLock = toml::from_str(content).map_err(|_| TomlError)?;
    if lock.version.is_none() && lock.package.is_empty() && lock.root.is_none() {
        return Err(TomlError);
    }
    lock.package
        .into_iter()
        .chain(lock.root)
        .map(|pkg| package(pkg, &lock.metadata))
        .collect()
}

fn package(pkg: CargoPackage, metadata: &toml::Table) -> Result<ResolvedPackage, TomlError> {
    if !cargo_version(&pkg.version) {
        return Err(TomlError);
    }
    let checksum = pkg.checksum.as_deref().or_else(|| {
        let source = pkg.source.as_deref()?;
        let key = format!("checksum {} {} ({source})", pkg.name, pkg.version);
        metadata
            .get(&key)?
            .as_str()
            .filter(|value| *value != "<none>")
    });
    let (kind, fingerprint) = resolution(pkg.source.as_deref(), checksum.map(str::to_string));
    Ok(ResolvedPackage {
        name: pkg.name,
        version: pkg.version,
        fingerprint,
        kind,
    })
}

fn resolution(source: Option<&str>, checksum: Option<String>) -> (ResolutionKind, String) {
    let Some(source) = source else {
        return (ResolutionKind::Workspace, checksum.unwrap_or_default());
    };
    if source.starts_with("registry+") || source.starts_with("sparse+") {
        return (ResolutionKind::Registry, checksum.unwrap_or_default());
    }
    if source.starts_with("git+") {
        return (
            ResolutionKind::Git,
            checksum.unwrap_or_else(|| git_query_fingerprint(source)),
        );
    }
    if source.starts_with("path+") {
        return (ResolutionKind::Directory, checksum.unwrap_or_default());
    }
    (
        ResolutionKind::Other,
        checksum.unwrap_or_else(|| source.to_string()),
    )
}
