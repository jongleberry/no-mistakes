use super::pbxproj_groups::{dict_entry, str_array_field, str_field};
use super::pbxproj_targets::TargetBuildContext;
use super::types::SwiftXcodeDiagnostic;
use crate::codebase::ts_resolver::normalize_path;
use apple_plist::Dictionary;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct SyncCollection {
    pub roots: Vec<PathBuf>,
    pub root_excludes: BTreeMap<PathBuf, Vec<PathBuf>>,
    pub added_members: Vec<PathBuf>,
    pub has_unresolved_sync: bool,
}

struct TargetSyncInfo<'a> {
    target_id: &'a str,
    name: &'a str,
    source_phase_ids: &'a BTreeSet<&'a str>,
    other_phase_ids: &'a BTreeSet<&'a str>,
}

pub(super) fn collect_sync_memberships(
    ctx: &TargetBuildContext<'_>,
    target_id: &str,
    name: &str,
    target_obj: &Dictionary,
    source_phase_ids: &BTreeSet<&str>,
    other_phase_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) -> SyncCollection {
    let info = TargetSyncInfo {
        target_id,
        name,
        source_phase_ids,
        other_phase_ids,
    };
    let mut out = SyncCollection::default();
    let owned: BTreeSet<&str> = str_array_field(target_obj, "fileSystemSynchronizedGroups")
        .into_iter()
        .collect();
    out.has_unresolved_sync = owned.iter().any(|id| !ctx.sync_roots.contains_key(*id));
    for (sync_id, root_dir) in ctx.sync_roots {
        let Some(sync_obj) = dict_entry(ctx.objects, sync_id) else {
            continue;
        };
        if owned.contains(sync_id.as_str()) {
            out.has_unresolved_sync |= !ctx.visible_set.iter().any(|p| p.starts_with(root_dir));
            out.roots.push(root_dir.clone());
            collect_owned_exceptions(
                ctx,
                sync_obj,
                root_dir,
                &info,
                &mut out.root_excludes,
                diagnostics,
            );
        } else {
            collect_unowned_exceptions(
                ctx,
                sync_obj,
                root_dir,
                &info,
                &mut out.added_members,
                diagnostics,
            );
        }
    }
    out
}

fn collect_owned_exceptions(
    ctx: &TargetBuildContext<'_>,
    sync_obj: &Dictionary,
    root_dir: &Path,
    info: &TargetSyncInfo<'_>,
    root_excludes: &mut BTreeMap<PathBuf, Vec<PathBuf>>,
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) {
    for exc_id in str_array_field(sync_obj, "exceptions") {
        let Some(exc) = dict_entry(ctx.objects, exc_id) else {
            continue;
        };
        match str_field(exc, "isa").unwrap_or_default() {
            "PBXFileSystemSynchronizedBuildFileExceptionSet" => {
                if exception_matches_target(ctx.objects, exc, info) {
                    let entry = root_excludes.entry(root_dir.to_path_buf()).or_default();
                    for rel in str_array_field(exc, "membershipExceptions") {
                        entry.push(PathBuf::from(rel));
                    }
                }
            }
            "PBXFileSystemSynchronizedBuildPhaseMembershipExceptionSet" => {
                let Some(phase_id) = str_field(exc, "buildPhase") else {
                    continue;
                };
                if info.source_phase_ids.contains(phase_id)
                    || !info.other_phase_ids.contains(phase_id)
                {
                    continue;
                }
                for rel in str_array_field(exc, "membershipExceptions") {
                    if rel.ends_with(".swift") {
                        diagnostics.push(SwiftXcodeDiagnostic {
                            path: ctx.pbxproj_path.to_path_buf(),
                            message: format!(
                                "Synchronized build-phase exception moves `{rel}` out of Sources in target `{}`",
                                info.name
                            ),
                        });
                    }
                }
            }
            other if exception_matches_target(ctx.objects, exc, info) => {
                report_unsupported_exc(ctx, other, info.name, diagnostics);
            }
            _ => {}
        }
    }
}

fn collect_unowned_exceptions(
    ctx: &TargetBuildContext<'_>,
    sync_obj: &Dictionary,
    root_dir: &Path,
    info: &TargetSyncInfo<'_>,
    added_members: &mut Vec<PathBuf>,
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) {
    for exc_id in str_array_field(sync_obj, "exceptions") {
        let Some(exc) = dict_entry(ctx.objects, exc_id) else {
            continue;
        };
        match str_field(exc, "isa").unwrap_or_default() {
            "PBXFileSystemSynchronizedBuildFileExceptionSet"
                if exception_matches_target(ctx.objects, exc, info) =>
            {
                push_visible_swift(ctx, root_dir, exc, added_members);
            }
            "PBXFileSystemSynchronizedBuildPhaseMembershipExceptionSet"
                if str_field(exc, "buildPhase")
                    .is_some_and(|pid| info.source_phase_ids.contains(pid)) =>
            {
                push_visible_swift(ctx, root_dir, exc, added_members);
            }
            other if exception_matches_target(ctx.objects, exc, info) => {
                report_unsupported_exc(ctx, other, info.name, diagnostics);
            }
            _ => {}
        }
    }
}

fn report_unsupported_exc(
    ctx: &TargetBuildContext<'_>,
    isa: &str,
    target_name: &str,
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) {
    diagnostics.push(SwiftXcodeDiagnostic {
        path: ctx.pbxproj_path.to_path_buf(),
        message: format!(
            "Unsupported synchronized exception set `{isa}` in target `{target_name}`"
        ),
    });
}

fn exception_matches_target(
    objects: &Dictionary,
    exc: &Dictionary,
    info: &TargetSyncInfo<'_>,
) -> bool {
    let Some(exc_tid) = str_field(exc, "target") else {
        return false;
    };
    exc_tid == info.target_id
        || dict_entry(objects, exc_tid)
            .and_then(|t| str_field(t, "name"))
            .is_some_and(|tname| tname == info.name)
}

fn push_visible_swift(
    ctx: &TargetBuildContext<'_>,
    root_dir: &Path,
    exc: &Dictionary,
    out: &mut Vec<PathBuf>,
) {
    for rel in str_array_field(exc, "membershipExceptions") {
        let path = normalize_path(&root_dir.join(rel));
        if path.extension().and_then(|e| e.to_str()) == Some("swift")
            && ctx.visible_set.contains(&path)
        {
            out.push(path);
        }
    }
}
