use super::super::super::diagnostics::Reason;
use super::super::super::shared::Target;
use super::targets::inspect_project;
use super::AngularManifest;
use crate::codebase::angular_workspace::{self, UnreadableKind};

/// Derive the `dead-exports` view (`fileReplacements` targets, server
/// entrypoints and SSR `ssr.entry` handlers) from the shared Angular workspace
/// model, which reads each manifest once through the request `SourceStore`.
pub(super) fn inspect(target: &Target) -> AngularManifest {
    let mut out = AngularManifest {
        server_entry: false,
        ssr_entry: false,
        replaced_files: Vec::new(),
        malformed_manifests: Vec::new(),
    };
    let visible = target.visible_files();
    let workspace = angular_workspace::load(&target.root, visible.iter(), &target.sources);
    for project in &workspace.projects {
        inspect_project(target, project, visible, &mut out);
    }
    for manifest in &workspace.unreadable {
        let in_dir = manifest
            .manifest
            .parent()
            .is_some_and(|dir| target.abs_file.starts_with(dir));
        if in_dir {
            let reason = match manifest.kind {
                UnreadableKind::Read => Reason::OperationalError,
                UnreadableKind::Parse => Reason::ParseError,
            };
            out.malformed_manifests.push((
                manifest.manifest.clone(),
                reason,
                manifest.message.clone(),
            ));
        }
    }
    out.replaced_files.sort();
    out.replaced_files.dedup();
    out.malformed_manifests.sort_by(|a, b| a.0.cmp(&b.0));
    out
}
