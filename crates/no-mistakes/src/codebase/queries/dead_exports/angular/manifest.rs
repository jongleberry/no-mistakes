use super::super::super::diagnostics::Reason;
use super::super::super::shared::Target;
use super::targets::{inspect_project_targets, mentions_angular_executor};
use super::AngularManifest;
use crate::fx::PathSet;
use serde_json::Value;
use std::path::Path;

/// Reads Angular CLI (`angular.json`) and Nx (`project.json`) build manifests
/// via the request `SourceStore` so `dead-exports` recognizes `fileReplacements`
/// targets, server entrypoints, and SSR `ssr.entry` handlers.
pub(super) fn inspect(target: &Target) -> AngularManifest {
    let mut out = AngularManifest {
        server_entry: false,
        ssr_entry: false,
        replaced_files: Vec::new(),
        malformed_manifests: Vec::new(),
    };
    let visible = target.visible_files();
    for manifest in visible {
        match manifest.file_name().and_then(|n| n.to_str()) {
            Some("angular.json") => inspect_angular_json(target, manifest, visible, &mut out),
            Some("project.json") => inspect_nx_project_json(target, manifest, visible, &mut out),
            _ => {}
        }
    }
    out.replaced_files.sort();
    out.replaced_files.dedup();
    out.malformed_manifests.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn in_manifest_dir(target: &Target, manifest: &Path) -> bool {
    manifest
        .parent()
        .is_some_and(|dir| target.abs_file.starts_with(dir))
}

fn record_malformed(
    target: &Target,
    manifest: &Path,
    reason: Reason,
    message: String,
    out: &mut AngularManifest,
) {
    if in_manifest_dir(target, manifest) {
        out.malformed_manifests
            .push((manifest.to_path_buf(), reason, message));
    }
}

pub(super) fn parse_jsonc(source: &str) -> Result<Value, String> {
    jsonc_parser::parse_to_serde_value::<Option<Value>>(
        source,
        &crate::config::jsonc_parse_options(),
    )
    .map_err(|err| err.to_string())?
    .ok_or_else(|| "empty document".to_string())
}

fn read_jsonc(
    target: &Target,
    manifest: &Path,
    out: &mut AngularManifest,
    only_if_angular: bool,
) -> Option<Value> {
    let source = match target.sources.read_source_path(manifest) {
        Ok(source) => source,
        Err(err) => {
            // An unreadable `project.json` cannot be checked for its executor,
            // so treat it as possibly Angular (still scoped to its folder).
            record_malformed(
                target,
                manifest,
                Reason::OperationalError,
                err.to_string(),
                out,
            );
            return None;
        }
    };
    if only_if_angular && !mentions_angular_executor(&source) {
        return None;
    }
    match parse_jsonc(&source) {
        Ok(value) => Some(value),
        Err(err) => {
            let message = format!("invalid Angular manifest JSON: {err}");
            record_malformed(target, manifest, Reason::ParseError, message, out);
            None
        }
    }
}

fn inspect_angular_json(
    target: &Target,
    manifest: &Path,
    visible: &PathSet,
    out: &mut AngularManifest,
) {
    let Some(value) = read_jsonc(target, manifest, out, false) else {
        return;
    };
    if let (Some(base_dir), Some(projects)) = (
        manifest.parent(),
        value.get("projects").and_then(Value::as_object),
    ) {
        for project in projects.values() {
            inspect_project_targets(target, base_dir, project, visible, out);
        }
    }
}

fn inspect_nx_project_json(
    target: &Target,
    manifest: &Path,
    visible: &PathSet,
    out: &mut AngularManifest,
) {
    let Some(value) = read_jsonc(target, manifest, out, true) else {
        return;
    };
    let base_dir = nx_workspace_root(&target.root, manifest, visible);
    inspect_project_targets(target, base_dir, &value, visible, out);
}

fn nx_workspace_root<'a>(repo_root: &'a Path, manifest: &'a Path, visible: &PathSet) -> &'a Path {
    manifest
        .ancestors()
        .skip(1)
        .take_while(|p| p.starts_with(repo_root))
        .find(|p| visible.contains(&p.join("nx.json")) || visible.contains(&p.join("angular.json")))
        .unwrap_or(repo_root)
}
