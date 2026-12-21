use super::pbxproj_groups::{dict_entry, str_array_field, str_field};
use crate::codebase::swift::SwiftTargetFacts;
use apple_plist::Dictionary;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

const TEST_PRODUCT_TYPES: &[&str] = &[
    "com.apple.product-type.bundle.unit-test",
    "com.apple.product-type.bundle.ui-testing",
];

pub(super) struct TargetBuildContext<'a> {
    pub objects: &'a Dictionary,
    pub file_paths: &'a BTreeMap<String, PathBuf>,
    pub sync_roots: &'a BTreeMap<String, PathBuf>,
    pub local_pkg_by_id: &'a BTreeMap<String, String>,
    pub visible_set: &'a BTreeSet<&'a PathBuf>,
}

pub(super) fn build_target(
    ctx: &TargetBuildContext<'_>,
    name: &str,
    target_obj: &Dictionary,
    cross_project_deps: &mut Vec<(String, PathBuf, String)>,
) -> SwiftTargetFacts {
    let product_type = str_field(target_obj, "productType").unwrap_or_default();
    let is_test = TEST_PRODUCT_TYPES.contains(&product_type);
    let members = collect_source_members(ctx, target_obj);
    let (roots, root_excludes) = collect_sync_roots(ctx, name, target_obj);
    let (dependencies, local_dependencies, product_packages) =
        collect_dependencies(ctx, name, target_obj, cross_project_deps);
    SwiftTargetFacts {
        name: name.to_string(),
        is_test,
        dependencies,
        local_dependencies,
        product_packages,
        guessed_root: false,
        roots,
        sources: None,
        exclude: Vec::new(),
        root_excludes,
        members,
    }
}

fn collect_source_members(ctx: &TargetBuildContext<'_>, target_obj: &Dictionary) -> Vec<PathBuf> {
    let mut members = Vec::new();
    for phase_id in str_array_field(target_obj, "buildPhases") {
        let Some(phase) = dict_entry(ctx.objects, phase_id) else {
            continue;
        };
        if str_field(phase, "isa") != Some("PBXSourcesBuildPhase") {
            continue;
        }
        for build_file_id in str_array_field(phase, "files") {
            let Some(file_ref_id) =
                dict_entry(ctx.objects, build_file_id).and_then(|bf| str_field(bf, "fileRef"))
            else {
                continue;
            };
            if let Some(path) = ctx.file_paths.get(file_ref_id) {
                if path.extension().and_then(|e| e.to_str()) == Some("swift")
                    && ctx.visible_set.contains(path)
                {
                    members.push(path.clone());
                }
            }
        }
    }
    members.sort();
    members.dedup();
    members
}

fn collect_sync_roots(
    ctx: &TargetBuildContext<'_>,
    name: &str,
    target_obj: &Dictionary,
) -> (Vec<PathBuf>, BTreeMap<PathBuf, Vec<PathBuf>>) {
    let mut roots = Vec::new();
    let mut root_excludes: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
    for sync_id in str_array_field(target_obj, "fileSystemSynchronizedGroups") {
        let Some(root_dir) = ctx.sync_roots.get(sync_id) else {
            continue;
        };
        roots.push(root_dir.clone());
        let Some(sync_obj) = dict_entry(ctx.objects, sync_id) else {
            continue;
        };
        for exc_id in str_array_field(sync_obj, "exceptions") {
            let Some(exc) = dict_entry(ctx.objects, exc_id) else {
                continue;
            };
            if str_field(exc, "isa") != Some("PBXFileSystemSynchronizedBuildFileExceptionSet") {
                continue;
            }
            let exc_target = str_field(exc, "target")
                .and_then(|tid| dict_entry(ctx.objects, tid))
                .and_then(|t| str_field(t, "name"));
            if exc_target == Some(name) {
                let entry = root_excludes.entry(root_dir.clone()).or_default();
                for rel in str_array_field(exc, "membershipExceptions") {
                    entry.push(PathBuf::from(rel));
                }
            }
        }
    }
    (roots, root_excludes)
}

fn collect_dependencies(
    ctx: &TargetBuildContext<'_>,
    name: &str,
    target_obj: &Dictionary,
    cross_project_deps: &mut Vec<(String, PathBuf, String)>,
) -> (Vec<String>, BTreeSet<String>, BTreeMap<String, String>) {
    let mut dependencies = Vec::new();
    let mut local_dependencies = BTreeSet::new();
    let mut product_packages = BTreeMap::new();
    for dep_id in str_array_field(target_obj, "dependencies") {
        let Some(dep) = dict_entry(ctx.objects, dep_id) else {
            continue;
        };
        if let Some(dep_name) = str_field(dep, "target")
            .and_then(|tid| dict_entry(ctx.objects, tid))
            .and_then(|t| str_field(t, "name"))
        {
            dependencies.push(dep_name.to_string());
            local_dependencies.insert(dep_name.to_string());
        } else if let Some(proxy) =
            str_field(dep, "targetProxy").and_then(|pid| dict_entry(ctx.objects, pid))
        {
            if let (Some(portal_id), Some(remote_info)) = (
                str_field(proxy, "containerPortal"),
                str_field(proxy, "remoteInfo"),
            ) {
                if let Some(other_proj) = ctx.file_paths.get(portal_id) {
                    cross_project_deps.push((
                        name.to_string(),
                        other_proj.clone(),
                        remote_info.to_string(),
                    ));
                }
            }
        }
    }
    for pkg_dep_id in str_array_field(target_obj, "packageProductDependencies") {
        let Some(pkg_dep) = dict_entry(ctx.objects, pkg_dep_id) else {
            continue;
        };
        let Some(product_name) = str_field(pkg_dep, "productName") else {
            continue;
        };
        dependencies.push(product_name.to_string());
        if let Some(pkg_id) = str_field(pkg_dep, "package") {
            if let Some(identity) = ctx.local_pkg_by_id.get(pkg_id) {
                product_packages.insert(product_name.to_string(), identity.clone());
            }
        }
    }
    dependencies.sort();
    dependencies.dedup();
    (dependencies, local_dependencies, product_packages)
}
