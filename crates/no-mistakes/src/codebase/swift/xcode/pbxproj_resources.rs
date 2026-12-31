use super::pbxproj_groups::{dict_entry, str_array_field, str_field};
use super::pbxproj_targets::TargetBuildContext;
use crate::codebase::swift::SwiftResource;
use apple_plist::Dictionary;
use std::path::Path;

pub(super) fn collect_resources(
    ctx: &TargetBuildContext<'_>,
    target_obj: &Dictionary,
) -> Vec<SwiftResource> {
    let mut resources = Vec::new();
    for phase_id in str_array_field(target_obj, "buildPhases") {
        let Some(phase) = dict_entry(ctx.objects, phase_id) else {
            continue;
        };
        if str_field(phase, "isa") != Some("PBXResourcesBuildPhase") {
            continue;
        }
        for build_file_id in str_array_field(phase, "files") {
            let Some(file_ref_id) =
                dict_entry(ctx.objects, build_file_id).and_then(|bf| str_field(bf, "fileRef"))
            else {
                continue;
            };
            if let Some(path) = ctx.file_paths.get(file_ref_id) {
                push_resource(&mut resources, path);
            } else if let Some(variants) = ctx.variant_groups.get(file_ref_id) {
                for path in variants {
                    push_resource(&mut resources, path);
                }
            }
        }
    }
    resources.sort_by(|a, b| a.path.cmp(&b.path));
    resources.dedup_by(|a, b| a.path == b.path);
    resources
}

fn push_resource(resources: &mut Vec<SwiftResource>, path: &Path) {
    resources.push(SwiftResource {
        path: path.to_string_lossy().into_owned(),
        copies_whole: true,
        resolved_path: Some(path.to_path_buf()),
    });
}
