use serde::Deserialize;
use std::collections::BTreeMap;

use classify::classify_non_registry_specifier;
pub use classify::is_registry_tarball_url;
pub use importers_bun::parse_bun_importers;
pub use importers_npm::parse_npm_importers;
pub use importers_yarn::parse_yarn_importers;
pub use registry_bun::check_bun_registry_resolutions;
pub use registry_npm::check_npm_registry_resolutions;
pub use registry_yarn::check_yarn_registry_resolutions;

mod classify;
mod importers_bun;
mod importers_npm;
mod importers_yarn;
mod registry_bun;
mod registry_npm;
mod registry_npm_v1;
mod registry_yarn;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JsLockfileFormat {
    Pnpm,
    Npm,
    Yarn,
    Bun,
}

impl JsLockfileFormat {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pnpm => "pnpm",
            Self::Npm => "npm",
            Self::Yarn => "yarn",
            Self::Bun => "bun",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormatResolutionError {
    BinaryBunLock,
    Unsupported(String),
}

pub fn resolve_js_lockfile_format(
    basename: Option<&str>,
    explicit: Option<JsLockfileFormat>,
) -> Result<JsLockfileFormat, FormatResolutionError> {
    if let Some(format) = explicit {
        if format == JsLockfileFormat::Bun && basename == Some("bun.lockb") {
            return Err(FormatResolutionError::BinaryBunLock);
        }
        return Ok(format);
    }
    match basename {
        Some("pnpm-lock.yaml") => Ok(JsLockfileFormat::Pnpm),
        Some("package-lock.json" | "npm-shrinkwrap.json") => Ok(JsLockfileFormat::Npm),
        Some("yarn.lock") => Ok(JsLockfileFormat::Yarn),
        Some("bun.lock") => Ok(JsLockfileFormat::Bun),
        Some("bun.lockb") => Err(FormatResolutionError::BinaryBunLock),
        other => Err(FormatResolutionError::Unsupported(
            other.unwrap_or("<unknown>").to_owned(),
        )),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NonRegistryResolution {
    pub package: String,
    pub reason: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WorkspaceImporter {
    pub path: String,
    pub dependencies: Vec<WorkspaceImporterDep>,
    pub dev_dependencies: Vec<WorkspaceImporterDep>,
    pub optional_dependencies: Vec<WorkspaceImporterDep>,
    pub peer_dependencies: Option<Vec<WorkspaceImporterDep>>,
    pub merged_manifest_fields: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceImporterDep {
    pub alias: String,
    pub resolution_name: Option<String>,
    pub specifier: String,
    pub resolved_workspace_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImporterParseError {
    Malformed(String),
    UnsupportedVersion(String),
    NoImporters(String),
}

pub(super) fn normalize_rel_path(path: &str) -> String {
    let trimmed = path.trim_start_matches("./").trim_end_matches('/');
    if trimmed.is_empty() {
        ".".to_owned()
    } else {
        trimmed.to_owned()
    }
}

pub(super) fn strip_bom(content: &str) -> &str {
    content.strip_prefix('\u{FEFF}').unwrap_or(content)
}

pub(super) fn npm_alias_target(specifier: &str) -> Option<String> {
    let rest = specifier.strip_prefix("npm:")?;
    let name = if let Some(after_at) = rest.strip_prefix('@') {
        let slash = after_at.find('/')?;
        let after_slash = &after_at[slash + 1..];
        let name_end = slash + 1 + after_slash.find('@').unwrap_or(after_slash.len());
        &rest[..=name_end]
    } else {
        let end = rest.find('@').unwrap_or(rest.len());
        &rest[..end]
    };
    (!name.is_empty()).then(|| name.to_owned())
}

pub(super) fn read_string_map(
    obj: &serde_json::Map<String, serde_json::Value>,
    field: &str,
) -> Result<Vec<(String, String)>, ImporterParseError> {
    let Some(value) = obj.get(field) else {
        return Ok(Vec::new());
    };
    let Some(map) = value.as_object() else {
        return Err(ImporterParseError::Malformed(format!(
            "`{field}` must be an object"
        )));
    };
    let mut entries = Vec::with_capacity(map.len());
    for (k, v) in map {
        let Some(spec) = v.as_str() else {
            return Err(ImporterParseError::Malformed(format!(
                "`{field}.{k}` must be a string"
            )));
        };
        entries.push((k.clone(), spec.to_owned()));
    }
    Ok(entries)
}

pub(super) fn build_json_importer(
    path: String,
    obj: &serde_json::Map<String, serde_json::Value>,
    mut resolve_dep: impl FnMut(String, String) -> WorkspaceImporterDep,
) -> Result<WorkspaceImporter, ImporterParseError> {
    let mut read_deps = |field: &str| {
        read_string_map(obj, field).map(|entries| {
            entries
                .into_iter()
                .map(|(alias, specifier)| resolve_dep(alias, specifier))
                .collect::<Vec<_>>()
        })
    };
    let dependencies = read_deps("dependencies")?;
    let dev_dependencies = read_deps("devDependencies")?;
    let optional_dependencies = read_deps("optionalDependencies")?;
    let peer_raw = read_deps("peerDependencies")?;
    let peer_dependencies = (!peer_raw.is_empty()).then_some(peer_raw);
    Ok(WorkspaceImporter {
        path,
        dependencies,
        dev_dependencies,
        optional_dependencies,
        peer_dependencies,
        merged_manifest_fields: false,
    })
}

pub(super) type ImporterMap = BTreeMap<String, WorkspaceImporter>;

#[cfg(test)]
mod tests;
