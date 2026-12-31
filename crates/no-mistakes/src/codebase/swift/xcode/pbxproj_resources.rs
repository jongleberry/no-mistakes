use super::pbxproj_groups::{dict_entry, str_array_field, str_field};
use super::pbxproj_targets::TargetBuildContext;
use crate::codebase::swift::{SwiftResource, SwiftResourcePath};
use apple_plist::Dictionary;
use std::collections::BTreeSet;
use std::path::PathBuf;

pub(super) fn collect_resources(
    ctx: &TargetBuildContext<'_>,
    target_obj: &Dictionary,
) -> Vec<SwiftResource> {
    let mut paths = BTreeSet::<PathBuf>::new();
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
                paths.insert(path.clone());
            } else if let Some(variants) = ctx.variant_groups.get(file_ref_id) {
                paths.extend(variants.iter().cloned());
            }
        }
    }
    paths
        .into_iter()
        .map(|path| SwiftResource {
            path: SwiftResourcePath::Resolved(path),
            copies_whole: true,
        })
        .collect()
}
