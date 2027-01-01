use super::super::diagnostics::Reason;
use super::super::shared::Target;
use crate::codebase::dependencies::graph::SymbolIndex;
use crate::codebase::ts_symbols::Export;
use std::path::{Path, PathBuf};

mod manifest;
mod targets;

pub(super) struct AngularManifest {
    pub(super) server_entry: bool,
    pub(super) ssr_entry: bool,
    pub(super) replaced_files: Vec<PathBuf>,
    pub(super) malformed_manifests: Vec<(PathBuf, Reason, String)>,
}

pub(super) fn inspect(target: &Target) -> AngularManifest {
    manifest::inspect(target)
}

pub(super) fn server_contract(manifest: &AngularManifest, export: &Export) -> Option<&'static str> {
    ((manifest.server_entry && super::next::is_default_value(export))
        || (manifest.ssr_entry && is_ssr_request_handler(export)))
    .then_some("angular-server")
}

fn is_ssr_request_handler(export: &Export) -> bool {
    !export.is_type_only
        && export.kind != crate::codebase::ts_symbols::ExportKind::Default
        && export.name == "reqHandler"
}

pub(super) fn apply_malformed(
    manifest: &AngularManifest,
    diagnostics: &mut super::super::diagnostics::QueryDiagnostics,
    root: &Path,
) {
    for (path, reason, message) in &manifest.malformed_manifests {
        diagnostics.record_gap(path, root, *reason, message.clone());
    }
}

pub(super) fn replacement_importers(
    manifest: &AngularManifest,
    index: &SymbolIndex,
    export: Option<&Export>,
    name: &str,
    root: &Path,
    mut direct: Vec<String>,
) -> (Vec<String>, bool) {
    let direct_empty = direct.is_empty();
    for replaced in &manifest.replaced_files {
        let extra = match export {
            Some(export) => {
                super::super::reverse::export_importer_paths(index, replaced, export, root)
            }
            None => super::super::reverse::direct_importer_paths(index, replaced, name, root),
        };
        direct.extend(extra);
    }
    direct.sort();
    direct.dedup();
    let via_replacement = direct_empty && !direct.is_empty();
    (direct, via_replacement)
}

pub(super) fn row_reason(
    via_replacement: bool,
    manifest: &AngularManifest,
    target: &Target,
    export: Option<&Export>,
    config: &crate::config::v2::schema::NoMistakesConfig,
    vitest: &super::framework::Selection,
) -> Option<&'static str> {
    if via_replacement {
        return Some("angular-file-replacement");
    }
    let export = export?;
    super::next::contract(target, export, config)
        .or_else(|| server_contract(manifest, export))
        .or_else(|| {
            super::framework::contract(
                target,
                export,
                config,
                *vitest == super::framework::Selection::Active,
            )
        })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
