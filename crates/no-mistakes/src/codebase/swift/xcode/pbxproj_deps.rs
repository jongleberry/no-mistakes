use super::pbxproj_groups::{dict_entry, str_array_field, str_field};
use super::pbxproj_targets::TargetBuildContext;
use super::types::SwiftXcodeDiagnostic;
use apple_plist::Dictionary;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// Identity of the package that a product dependency names in its `package` field.
fn package_reference_identity(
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
    let name = url.trim_end_matches('/').rsplit(['/', ':']).next()?;
    let name = name.strip_suffix(".git").unwrap_or(name);
    Some(name.to_ascii_lowercase())
}

pub(super) fn collect_dependencies(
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
