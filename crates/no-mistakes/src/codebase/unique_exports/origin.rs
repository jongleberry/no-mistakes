use super::types::export_source_load_kind;
use super::{ExportBucket, ExportOrigin, SourceFile};
use crate::codebase::ts_resolver::ImportResolverFacade;
use crate::codebase::ts_symbols::{Export, ExportKind};
use crate::codebase::workspace_resolution::WorkspaceMap;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub(super) fn find_target_export_origin<R: ImportResolverFacade>(
    target: &Path,
    (imported, type_only): (&str, bool),
    files: &HashMap<PathBuf, SourceFile>,
    resolver: &R,
    workspace: &WorkspaceMap,
    remapper: &crate::codebase::ts_source::FrozenPathRemapper,
    visiting: &mut HashSet<PathBuf>,
) -> Option<ExportOrigin> {
    OriginSearch {
        files,
        resolver,
        workspace,
        remapper,
        visiting,
    }
    .find(target, imported, type_only)
}

struct OriginSearch<'a, R: ImportResolverFacade> {
    files: &'a HashMap<PathBuf, SourceFile>,
    resolver: &'a R,
    workspace: &'a WorkspaceMap,
    remapper: &'a crate::codebase::ts_source::FrozenPathRemapper,
    visiting: &'a mut HashSet<PathBuf>,
}

impl<R: ImportResolverFacade> OriginSearch<'_, R> {
    fn find(&mut self, target: &Path, imported: &str, type_only: bool) -> Option<ExportOrigin> {
        let target = self.remapper.remap(target)?;
        let file = self.files.get(&target)?;
        // A disabled re-export target is absent from ordinary analysis. Keep
        // that fallback identity when accounting is requested as well, so the
        // additive audit flag cannot change active duplicate findings.
        if file.disabled {
            return None;
        }
        if imported == "*" {
            return Some(super::forms::namespace_origin(
                file,
                self.files,
                self.resolver,
                self.workspace,
                self.remapper,
            ));
        }
        if !self.visiting.insert(target.clone()) {
            return None;
        }

        // A declaration alone is still the shared origin of type-only
        // barrels. Prefer the imported type only if it is published too.
        let has_type = type_only
            && file.symbols.exports.iter().any(|export| {
                export.is_type_only
                    && crate::codebase::ts_symbols::export_public_name(export) == imported
            });
        let found = file
            .symbols
            .exports
            .iter()
            // Origin lookup carries directive provenance to a re-export even
            // for ordinary checks. The caller suppresses that re-export
            // consistently with audit mode; only file-disabled sources stay
            // absent through the early return above.
            .filter(|export| !has_type || !export.separate_from_type_import(&file.symbols))
            .find_map(|export| self.find_export(file, export, imported, type_only));
        self.visiting.remove(&target);
        found
    }

    fn find_export(
        &mut self,
        file: &SourceFile,
        export: &Export,
        imported: &str,
        type_only: bool,
    ) -> Option<ExportOrigin> {
        match &export.kind {
            ExportKind::Default if imported == "default" => Some(origin_for_export(
                file,
                export,
                ExportBucket::from_export(export),
            )),
            ExportKind::ReExport {
                source,
                imported: reimported,
            } if export.name == imported => {
                self.explicit_reexport_origin(file, export, source, reimported, type_only)
            }
            ExportKind::ReExport {
                source,
                imported: reimported,
            } if export.name == "*" && reimported == "*" => resolve_export_source(
                source,
                &file.path,
                self.resolver,
                self.workspace,
                self.remapper,
                export_source_load_kind(export),
            )
            .and_then(|resolved| self.find(&resolved, imported, type_only || export.is_type_only))
            .map(|origin| self.with_current_suppression(file, export, origin)),
            _ if export.name == imported => Some(origin_for_export(
                file,
                export,
                ExportBucket::from_export(export),
            )),
            _ => None,
        }
    }

    fn explicit_reexport_origin(
        &mut self,
        file: &SourceFile,
        export: &Export,
        source: &str,
        reimported: &str,
        type_only: bool,
    ) -> Option<ExportOrigin> {
        let resolved_origin = resolve_export_source(
            source,
            &file.path,
            self.resolver,
            self.workspace,
            self.remapper,
            export_source_load_kind(export),
        )
        .and_then(|resolved| self.find(&resolved, reimported, type_only || export.is_type_only));
        let Some(mut origin) = resolved_origin else {
            return Some(origin_for_export(
                file,
                export,
                ExportBucket::from_export(export),
            ));
        };
        if export.is_type_only {
            origin.bucket = ExportBucket::Type;
        }
        Some(self.with_current_suppression(file, export, origin))
    }

    fn with_current_suppression(
        &self,
        file: &SourceFile,
        export: &Export,
        mut origin: ExportOrigin,
    ) -> ExportOrigin {
        if let Some(location) = super::collector::current_suppression_location(file, export) {
            origin.suppressed = true;
            origin.suppression_location = Some(location);
        }
        origin
    }
}

pub(super) fn origin_for_export(
    file: &SourceFile,
    export: &Export,
    bucket: ExportBucket,
) -> ExportOrigin {
    let suppression_location = super::collector::current_suppression_location(file, export);
    ExportOrigin {
        file: file.rel.clone(),
        name: export.name.clone(),
        bucket,
        suppressed: suppression_location.is_some(),
        suppression_location,
    }
}

pub(super) fn resolve_export_source<R: ImportResolverFacade>(
    source: &str,
    importing_file: &Path,
    resolver: &R,
    workspace: &WorkspaceMap,
    remapper: &crate::codebase::ts_source::FrozenPathRemapper,
    load: crate::codebase::workspace_resolution::WorkspaceLoadKind,
) -> Option<PathBuf> {
    if let Some(path) = resolver.resolve(source, importing_file) {
        return remapper.remap(&path);
    }
    let workspace_path = workspace.resolve_from_with_conditions(
        source,
        importing_file,
        resolver.visible_files(),
        load,
        resolver.custom_conditions(importing_file),
    );
    workspace_path.and_then(|path| remapper.remap(&path))
}
