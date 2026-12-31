use super::pbxproj::package_reference_identity;
use super::pbxproj_groups::{dict_entry, str_array_field, str_field};
use super::pbxproj_resources::collect_resources;
use super::pbxproj_sync::collect_sync_memberships;
use super::types::SwiftXcodeDiagnostic;
use crate::codebase::swift::SwiftTargetFacts;
use apple_plist::Dictionary;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const TEST_PRODUCT_TYPES: &[&str] = &[
    "com.apple.product-type.bundle.unit-test",
    "com.apple.product-type.bundle.ui-testing",
];

pub(super) struct TargetBuildContext<'a> {
    pub objects: &'a Dictionary,
    pub pbxproj_path: &'a Path,
    pub file_paths: &'a BTreeMap<String, PathBuf>,
    pub variant_groups: &'a BTreeMap<String, Vec<PathBuf>>,
    pub sync_roots: &'a BTreeMap<String, PathBuf>,
    pub local_pkg_by_id: &'a BTreeMap<String, String>,
    pub visible_set: &'a BTreeSet<&'a PathBuf>,
}

pub(super) fn build_target(
    ctx: &TargetBuildContext<'_>,
    target_id: &str,
    name: &str,
    target_obj: &Dictionary,
    cross_project_deps: &mut Vec<(String, PathBuf, String)>,
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) -> SwiftTargetFacts {
    let product_type = str_field(target_obj, "productType").unwrap_or_default();
    let is_test = TEST_PRODUCT_TYPES.contains(&product_type);
    let (source_phase_ids, other_phase_ids) = partition_build_phases(ctx.objects, target_obj);
    let mut members = collect_source_members(ctx, name, &source_phase_ids, diagnostics);
    let sync = collect_sync_memberships(
        ctx,
        target_id,
        name,
        target_obj,
        &source_phase_ids,
        &other_phase_ids,
        diagnostics,
    );
    members.extend(sync.added_members);
    members.sort();
    members.dedup();
    let (dependencies, local_dependencies, product_packages) =
        collect_dependencies(ctx, name, target_obj, cross_project_deps, diagnostics);
    SwiftTargetFacts {
        name: name.to_string(),
        is_test,
        dependencies,
        local_dependencies,
        product_packages,
        import_packages: BTreeSet::new(),
        guessed_root: false,
        roots: sync.roots,
        resources: collect_resources(ctx, target_obj),
        sources: None,
        exclude: Vec::new(),
        root_excludes: sync.root_excludes,
        members,
    }
}

fn partition_build_phases<'a>(
    objects: &'a Dictionary,
    target_obj: &'a Dictionary,
) -> (BTreeSet<&'a str>, BTreeSet<&'a str>) {
    let mut sources = BTreeSet::new();
    let mut others = BTreeSet::new();
    for phase_id in str_array_field(target_obj, "buildPhases") {
        let Some(phase) = dict_entry(objects, phase_id) else {
            continue;
        };
        if str_field(phase, "isa") == Some("PBXSourcesBuildPhase") {
            sources.insert(phase_id);
        } else {
            others.insert(phase_id);
        }
    }
    (sources, others)
}

fn collect_source_members(
    ctx: &TargetBuildContext<'_>,
    name: &str,
    source_phase_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) -> Vec<PathBuf> {
    let mut members = Vec::new();
    for phase_id in source_phase_ids {
        let Some(phase) = dict_entry(ctx.objects, phase_id) else {
            continue;
        };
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
            } else if let Some(variants) = ctx.variant_groups.get(file_ref_id) {
                for path in variants {
                    if path.extension().and_then(|e| e.to_str()) == Some("swift")
                        && ctx.visible_set.contains(path)
                    {
                        members.push(path.clone());
                    }
                }
            } else if let Some(obj) = dict_entry(ctx.objects, file_ref_id) {
                if str_field(obj, "isa") == Some("PBXReferenceProxy") {
                    let label = str_field(obj, "path")
                        .or_else(|| str_field(obj, "name"))
                        .unwrap_or(file_ref_id);
                    diagnostics.push(SwiftXcodeDiagnostic {
                        path: ctx.pbxproj_path.to_path_buf(),
                        message: format!(
                            "PBXSourcesBuildPhase in target `{name}` references cross-project `PBXReferenceProxy` `{label}` which cannot be statically resolved to a local Swift source"
                        ),
                    });
                }
            }
        }
    }
    members
}

fn collect_dependencies(
    ctx: &TargetBuildContext<'_>,
    name: &str,
    target_obj: &Dictionary,
    cross_project_deps: &mut Vec<(String, PathBuf, String)>,
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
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
            if let Some(identity) =
                package_reference_identity(ctx.objects, ctx.local_pkg_by_id, pkg_id)
            {
                product_packages.insert(product_name.to_string(), identity);
            } else {
                diagnostics.push(SwiftXcodeDiagnostic {
                    path: ctx.pbxproj_path.to_path_buf(),
                    message: format!(
                        "Target `{name}` links package product `{product_name}` from package reference `{pkg_id}`, which is missing or incomplete in the project. In Xcode, remove the product from the target and add it again"
                    ),
                });
            }
        }
    }
    dependencies.sort();
    dependencies.dedup();
    (dependencies, local_dependencies, product_packages)
}
