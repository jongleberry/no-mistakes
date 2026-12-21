use crate::codebase::dotnet::DirectoryBuildPath;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Props,
    Targets,
}

impl Kind {
    pub(super) fn file_name(self) -> &'static str {
        match self {
            Self::Props => "Directory.Build.props",
            Self::Targets => "Directory.Build.targets",
        }
    }

    pub(super) fn property_name(self) -> &'static str {
        match self {
            Self::Props => "DirectoryBuildPropsPath",
            Self::Targets => "DirectoryBuildTargetsPath",
        }
    }
}

pub(super) enum TargetResolution {
    Found(PathBuf),
    Unresolved(String),
    Absent,
}

pub(super) fn try_record_override(
    name: &str,
    slots: (&mut DirectoryBuildPath, &mut DirectoryBuildPath),
    raw: &str,
    dirs: (&Path, &Path),
    properties: &BTreeMap<String, String>,
    uncertain: bool,
) -> bool {
    let slot = if name.eq_ignore_ascii_case("DirectoryBuildPropsPath") {
        slots.0
    } else if name.eq_ignore_ascii_case("DirectoryBuildTargetsPath") {
        slots.1
    } else {
        return false;
    };
    record_override(slot, raw, dirs.0, dirs.1, properties, uncertain);
    true
}

pub(super) fn record_override(
    slot: &mut DirectoryBuildPath,
    raw: &str,
    base: &Path,
    project_dir: &Path,
    properties: &BTreeMap<String, String>,
    uncertain: bool,
) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        apply_empty_override(slot, trimmed, uncertain);
        return;
    }
    let with_builtins = expand_builtin_props(trimmed, base, project_dir);
    let Some(expanded) = super::properties::expand_known(&with_builtins, properties) else {
        *slot = DirectoryBuildPath::Unresolved(trimmed.to_string());
        return;
    };
    let expanded = expanded.trim();
    if expanded.is_empty() {
        apply_empty_override(slot, trimmed, uncertain);
        return;
    }
    if expanded.contains("$(") || expanded.contains("@(") || expanded.contains("%(") {
        *slot = DirectoryBuildPath::Unresolved(trimmed.to_string());
        return;
    }
    let resolved = crate::codebase::dotnet::resolve_msbuild_path(project_dir, expanded);
    if uncertain {
        if *slot != DirectoryBuildPath::Explicit(resolved) {
            *slot = DirectoryBuildPath::Unresolved(trimmed.to_string());
        }
    } else {
        *slot = DirectoryBuildPath::Explicit(resolved);
    }
}

fn apply_empty_override(slot: &mut DirectoryBuildPath, raw: &str, uncertain: bool) {
    if !uncertain {
        *slot = DirectoryBuildPath::Auto;
    } else if matches!(slot, DirectoryBuildPath::Explicit(_)) {
        let label = if raw.is_empty() { "<empty>" } else { raw };
        *slot = DirectoryBuildPath::Unresolved(label.to_string());
    }
}

pub(super) fn resolve_target(
    file_name: &str,
    path: &DirectoryBuildPath,
    directory: &Path,
    inventory: &crate::fx::FxHashSet<&Path>,
) -> TargetResolution {
    match path {
        DirectoryBuildPath::Auto => directory
            .ancestors()
            .map(|dir| dir.join(file_name))
            .find(|candidate| inventory.contains(candidate.as_path()))
            .map_or(TargetResolution::Absent, TargetResolution::Found),
        DirectoryBuildPath::Explicit(target) => TargetResolution::Found(target.clone()),
        DirectoryBuildPath::Unresolved(raw) => TargetResolution::Unresolved(raw.clone()),
    }
}

fn expand_builtin_props(raw: &str, base: &Path, project_dir: &Path) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(rel) = rest.find("$(") {
        out.push_str(&rest[..rel]);
        let after = &rest[rel + 2..];
        let Some(end) = after.find(')') else {
            out.push_str(&rest[rel..]);
            return out;
        };
        let name = after[..end].trim();
        if name.eq_ignore_ascii_case("MSBuildThisFileDirectory") {
            let dir = no_mistakes_invocation::RepoPath::slash_portable_display(base);
            out.push_str(dir.trim_end_matches('/'));
            out.push('/');
        } else if name.eq_ignore_ascii_case("MSBuildProjectDirectory") {
            let dir = no_mistakes_invocation::RepoPath::slash_portable_display(project_dir);
            let trimmed = dir.trim_end_matches('/');
            if trimmed.is_empty() && dir.starts_with('/') {
                out.push('/');
            } else {
                out.push_str(trimmed);
            }
        } else {
            out.push_str(&rest[rel..=rel + 2 + end]);
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "directory_build_tests.rs"]
mod tests;
