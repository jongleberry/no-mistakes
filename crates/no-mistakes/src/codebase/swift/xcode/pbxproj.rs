use super::pbxproj_groups::{
    dict_entry, resolve_groups, str_array_field, str_field, GroupResolution,
};
use super::pbxproj_targets::{build_target, TargetBuildContext};
use super::types::{ParsedPbxProject, SwiftXcodeDiagnostic};
use super::workspace_packages::package_identity;
use crate::codebase::relative_path::relative_path_between;
use crate::codebase::swift::is_swift_manifest_file;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use apple_plist::{Dictionary, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) fn parse_pbxproj(
    project_path: &Path,
    all_files: &[PathBuf],
    sources: Option<&SourceStore>,
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) -> Option<ParsedPbxProject> {
    let pbxproj_path = project_path.join("project.pbxproj");
    let source = match SourceStore::read_prepared_or_open(sources, &pbxproj_path) {
        Ok(source) => source,
        Err(error) => {
            diagnostics.push(SwiftXcodeDiagnostic {
                path: pbxproj_path,
                message: format!(
                    "Cannot read `project.pbxproj` in configured `.xcodeproj`: {error}"
                ),
            });
            return None;
        }
    };
    parse_pbxproj_source(project_path, &pbxproj_path, &source, all_files, diagnostics)
}

pub(super) fn parse_pbxproj_source(
    project_path: &Path,
    pbxproj_path: &Path,
    source: &str,
    all_files: &[PathBuf],
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) -> Option<ParsedPbxProject> {
    let pbxproj_path = pbxproj_path.to_path_buf();
    let plist: Value = match apple_plist::from_slice(source.as_bytes()) {
        Ok(parsed) => parsed,
        Err(error) => {
            diagnostics.push(SwiftXcodeDiagnostic {
                path: pbxproj_path,
                message: format!("Malformed `project.pbxproj` OpenStep plist: {error}"),
            });
            return None;
        }
    };
    let Value::Dictionary(root_dict) = &plist else {
        diagnostics.push(SwiftXcodeDiagnostic {
            path: pbxproj_path,
            message: "`project.pbxproj` root value is not a dictionary".to_string(),
        });
        return None;
    };
    let Some(objects) = dict_entry(root_dict, "objects") else {
        diagnostics.push(SwiftXcodeDiagnostic {
            path: pbxproj_path,
            message: "`project.pbxproj` is missing an `objects` dictionary".to_string(),
        });
        return None;
    };
    let Some(root_obj) = str_field(root_dict, "rootObject").and_then(|id| dict_entry(objects, id))
    else {
        diagnostics.push(SwiftXcodeDiagnostic {
            path: pbxproj_path,
            message: "`project.pbxproj` is missing a valid `rootObject` PBXProject".to_string(),
        });
        return None;
    };
    let base_dir = project_path.parent().unwrap_or(project_path);
    let project_dir_rel = str_field(root_obj, "projectDirPath").unwrap_or_default();
    let project_root = if project_dir_rel.is_empty() {
        normalize_path(base_dir)
    } else {
        normalize_path(&base_dir.join(project_dir_rel))
    };
    let groups = str_field(root_obj, "mainGroup")
        .map(|id| resolve_groups(objects, id, &project_root, &pbxproj_path, diagnostics))
        .unwrap_or_default();
    let (local_package_paths, local_package_bindings, local_pkg_by_id) =
        collect_local_packages(objects, root_obj, &project_root, &groups, all_files);
    let visible_set: BTreeSet<&PathBuf> = all_files.iter().collect();
    let ctx = TargetBuildContext {
        objects,
        pbxproj_path: &pbxproj_path,
        file_paths: &groups.file_paths,
        variant_groups: &groups.variant_groups,
        sync_roots: &groups.sync_roots,
        local_pkg_by_id: &local_pkg_by_id,
        visible_set: &visible_set,
    };
    let mut targets = BTreeMap::new();
    let mut cross_project_deps = Vec::new();
    for target_id in str_array_field(root_obj, "targets") {
        let Some(target_obj) = dict_entry(objects, target_id) else {
            continue;
        };
        if str_field(target_obj, "isa") != Some("PBXNativeTarget") {
            continue;
        }
        let Some(name) = str_field(target_obj, "name").filter(|n| !n.is_empty()) else {
            continue;
        };
        let target = build_target(
            &ctx,
            target_id,
            name,
            target_obj,
            &mut cross_project_deps,
            diagnostics,
        );
        targets.insert(name.to_string(), target);
    }
    Some(ParsedPbxProject {
        project_path: normalize_path(project_path),
        pbxproj_path,
        project_root,
        targets,
        local_package_paths,
        local_package_bindings,
        cross_project_deps,
    })
}

fn collect_local_packages(
    objects: &Dictionary,
    root_obj: &Dictionary,
    project_root: &Path,
    groups: &GroupResolution,
    all_files: &[PathBuf],
) -> (
    Vec<String>,
    BTreeMap<String, String>,
    BTreeMap<String, String>,
) {
    let mut paths = Vec::new();
    let mut bindings = BTreeMap::new();
    let mut by_id = BTreeMap::new();
    for ref_id in str_array_field(root_obj, "packageReferences") {
        let Some(pkg_ref) = dict_entry(objects, ref_id) else {
            continue;
        };
        if str_field(pkg_ref, "isa") != Some("XCLocalSwiftPackageReference") {
            continue;
        }
        let Some(rel) = str_field(pkg_ref, "relativePath").filter(|r| !r.is_empty()) else {
            continue;
        };
        let identity = package_identity(&normalize_path(
            &no_mistakes_invocation::RepoPath::resolve_os_path(project_root, rel),
        ));
        paths.push(rel.to_string());
        bindings.insert(rel.to_string(), identity.clone());
        by_id.insert(ref_id.to_string(), identity);
    }
    // Projects made before Xcode 15 reference a local package as a plain folder.
    let package_dirs: BTreeSet<&Path> = all_files
        .iter()
        .filter(|path| is_swift_manifest_file(path))
        .filter_map(|path| path.parent())
        .collect();
    for dir in groups.file_paths.values() {
        if package_dirs.contains(dir.as_path()) {
            let rel = relative_path_between(project_root, dir);
            paths.push(rel.clone());
            bindings.insert(rel, package_identity(dir));
        }
    }
    paths.sort();
    paths.dedup();
    (paths, bindings, by_id)
}

/// Identity of the package that a product dependency names in its `package` field.
pub(super) fn package_reference_identity(
    objects: &Dictionary,
    local_pkg_by_id: &BTreeMap<String, String>,
    ref_id: &str,
) -> Option<String> {
    if let Some(identity) = local_pkg_by_id.get(ref_id) {
        return Some(identity.clone());
    }
    let url = dict_entry(objects, ref_id)
        .filter(|pkg_ref| str_field(pkg_ref, "isa") == Some("XCRemoteSwiftPackageReference"))
        .and_then(|pkg_ref| str_field(pkg_ref, "repositoryURL"))?;
    // SwiftPM uses the last URL component. A local package with the same
    // identity replaces the remote one.
    let name = url.trim_end_matches('/').rsplit(['/', ':']).next()?;
    let name = name.strip_suffix(".git").unwrap_or(name);
    Some(name.to_ascii_lowercase())
}
