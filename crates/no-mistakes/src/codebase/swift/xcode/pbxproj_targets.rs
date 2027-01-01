use super::pbxproj_deps::collect_dependencies;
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
) -> (SwiftTargetFacts, bool) {
    let product_type = str_field(target_obj, "productType").unwrap_or_default();
    let is_test = TEST_PRODUCT_TYPES.contains(&product_type);
    let (source_phase_ids, other_phase_ids) = partition_build_phases(ctx.objects, target_obj);
    let (mut members, unresolved_src) =
        collect_source_members(ctx, name, &source_phase_ids, diagnostics);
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
    let target = SwiftTargetFacts {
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
    };
    (
        target,
        is_test && (unresolved_src || sync.has_unresolved_sync),
    )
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

fn push_swift(path: &PathBuf, ctx: &TargetBuildContext<'_>, members: &mut Vec<PathBuf>) -> bool {
    if path.extension().and_then(|e| e.to_str()) != Some("swift") {
        return false;
    }
    if ctx.visible_set.contains(path) {
        members.push(path.clone());
        false
    } else {
        true
    }
}

fn collect_source_members(
    ctx: &TargetBuildContext<'_>,
    name: &str,
    source_phase_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) -> (Vec<PathBuf>, bool) {
    let (mut members, mut unresolved) = (Vec::new(), false);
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
                unresolved |= push_swift(path, ctx, &mut members);
            } else if let Some(variants) = ctx.variant_groups.get(file_ref_id) {
                for path in variants {
                    unresolved |= push_swift(path, ctx, &mut members);
                }
            } else if let Some(obj) = dict_entry(ctx.objects, file_ref_id) {
                let label = str_field(obj, "path").or_else(|| str_field(obj, "name"));
                if str_field(obj, "isa") == Some("PBXReferenceProxy") {
                    unresolved = true;
                    let label = label.unwrap_or(file_ref_id);
                    diagnostics.push(SwiftXcodeDiagnostic {
                        path: ctx.pbxproj_path.to_path_buf(),
                        message: format!(
                            "PBXSourcesBuildPhase in target `{name}` references cross-project `PBXReferenceProxy` `{label}` which cannot be statically resolved to a local Swift source"
                        ),
                    });
                } else if label.is_some_and(|l| l.ends_with(".swift")) {
                    unresolved = true;
                }
            }
        }
    }
    (members, unresolved)
}
