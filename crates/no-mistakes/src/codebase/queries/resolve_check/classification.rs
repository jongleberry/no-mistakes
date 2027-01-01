use super::alias_fallthrough::is_provided_without_alias;
use super::ignored::import_candidates;
use super::roles::{resolve_target_roles, RoleRequest};
use super::{ImportRow, ResolveCheckWarning, Status};
use crate::codebase::dependencies::extract::{ExtractedImport, ImportKind};
use crate::codebase::ts_resolver::{ImportResolver, VisiblePathLookup};
use crate::codebase::ts_source::{facts::TsFileFacts, SourceStore};
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use std::path::Path;

#[path = "ambient.rs"]
mod ambient;
pub(super) use ambient::AmbientModulesCache;
use ambient::{to_report_warnings, AmbientCheck};

include!("importer.rs");

/// Both standalone and prepared reports resolve the same collected facts.
pub(super) fn classify(
    imp: &ExtractedImport,
    index: usize,
    source: &str,
    importer: Importer<'_>,
    resolver: &ImportResolver,
    workspace: &IndexedWorkspaceMap,
    visible: &dyn VisiblePathLookup,
) -> (ImportRow, Vec<ResolveCheckWarning>) {
    if imp.computed {
        return (computed(source, imp.kind), Vec::new());
    }
    let specifier = imp.specifier.as_str();
    let equals_index = index
        .checked_sub(importer.facts.imports.len())
        .filter(|&i| i < importer.facts.namespaces.import_equals.len());
    let equals = equals_index.is_some();
    let ambient_imports = &importer.facts.namespaces.ambient_import_equals;
    let ambient = equals_index.is_some_and(|index| ambient_imports.contains(&index));
    let erased = ambient || importer.is_erased(imp, equals);
    let operation = if equals {
        ImportKind::Require
    } else if imp.kind == ImportKind::Static && importer.emit.node_module_mode() {
        crate::codebase::ts_resolver::node_static_import_kind(workspace, importer.file)
    } else {
        imp.kind
    };
    let types = (equals && erased).then(|| "types".to_owned());
    let conditions = types.as_slice();
    // Static imports in CommonJS declarations still read local types.
    let declaration_require = operation == ImportKind::Require
        && imp.kind == ImportKind::Static
        && is_declaration_file(importer.file);
    let mut classification = if types.is_some() || declaration_require {
        resolver.classify_type_require(specifier, importer.file, conditions, workspace, visible)
    } else {
        resolver.classify_import(specifier, importer.file, workspace, visible, operation)
    };
    let alternatives = importer.virtual_paths(imp, erased, &classification);
    for path in &alternatives {
        let candidate =
            resolver.classify_import(path, importer.file, workspace, visible, ImportKind::Type);
        if selected_target(&candidate, imp.kind, true).is_some() {
            classification = candidate;
            break;
        }
    }
    let target_path = selected_target(&classification, imp.kind, erased);
    let ambiguous_export = importer.ambiguous_export(imp, erased, ambient)
        && target_path.is_some_and(is_declaration_file);
    let mut warnings = Vec::new();
    let status = if ambiguous_export {
        Status::UnknownAlias
    } else if target_path.is_some() {
        Status::Resolved
    } else if (imp.kind == ImportKind::Type || types.is_some())
        && !workspace
            .version_candidates(importer.file, specifier)
            .is_empty()
    {
        Status::Unknown
    } else if specifier.starts_with('.') {
        Status::Unresolved
    } else if workspace.recognizes_specifier_from(specifier, importer.file) {
        let load = operation.into();
        if resolver.with_conditions(conditions, |combined| {
            workspace.imports_external_package_with_conditions(
                specifier,
                importer.file,
                load,
                combined,
            )
        }) {
            Status::External
        } else {
            Status::Unresolved
        }
    } else if resolver.rejects_installed_subpath(specifier, erased, importer.file, importer.sources)
    {
        match importer.ambient.check(
            specifier,
            importer.file,
            importer.root,
            importer.tsconfig_path,
            importer.sources,
            workspace,
        ) {
            AmbientCheck::Declared => Status::External,
            AmbientCheck::Incomplete(extra) => {
                warnings = to_report_warnings(extra, importer.root);
                Status::External
            }
            AmbientCheck::NotDeclared => Status::Unresolved,
        }
    } else if resolver.matches_alias(specifier)
        && !is_provided_without_alias(specifier, importer.file, workspace, importer.sources)
    {
        Status::Unresolved
    } else {
        Status::External
    };
    let mut candidates = Vec::new();
    if status == Status::Unresolved {
        for path in std::iter::once(specifier).chain(alternatives.iter().map(String::as_str)) {
            candidates.extend(import_candidates(
                resolver,
                (path, operation, conditions),
                erased,
                importer.file,
                importer.root,
                workspace,
                visible,
            ));
        }
    }
    let roles = resolve_target_roles(RoleRequest {
        specifier,
        require_load: imp.kind == ImportKind::Require,
        compiler_reference: importer
            .facts
            .compiler_reference(importer.file, imp.kind, index),
        status,
        erased: ambient
            || importer
                .facts
                .import_is_erased(importer.file, imp, equals, importer.role_emit),
        importer,
        classification: &classification,
        target_path,
        visible,
    });
    (
        ImportRow {
            specifier: source.to_owned(),
            kind: kind_str(imp.kind),
            status,
            resolved: target_path
                .filter(|_| !ambiguous_export)
                .map(|path| super::super::shared::rel_str(path, importer.root)),
            compiler_target: roles.compiler,
            runtime_target: roles.runtime,
            computed: false,
            ignored_by: None,
            candidates,
        },
        warnings,
    )
}

/// Keep the declaration form separate from its reported kind. An ordinary
/// require call can never be elided just because an alias uses the same path.
pub(super) fn import_rows(
    importer: Importer<'_>,
    resolver: &ImportResolver,
    workspace: &IndexedWorkspaceMap,
    visible: &dyn VisiblePathLookup,
) -> (Vec<ImportRow>, Vec<ResolveCheckWarning>) {
    let mut rows = Vec::new();
    let mut warnings = Vec::new();
    let mut push = |imp: &ExtractedImport, source: &str, index| {
        let (row, extra) = classify(imp, index, source, importer, resolver, workspace, visible);
        rows.push(row);
        warnings.extend(extra);
    };
    for (index, (imp, source)) in importer.facts.imports_with_source().enumerate() {
        push(imp, source, index);
        if let Some(type_import) = imp.mixed_type_operation() {
            push(&type_import, source, index);
        }
    }
    for (index, imp) in importer
        .facts
        .namespaces
        .import_equals
        .iter()
        .chain(&importer.facts.jsdoc.imports)
        .enumerate()
    {
        push(imp, &imp.specifier, importer.facts.imports.len() + index);
    }
    (rows, warnings)
}
