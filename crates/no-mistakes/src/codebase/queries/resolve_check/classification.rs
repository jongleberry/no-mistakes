use super::alias_fallthrough::is_provided_without_alias;
use super::ignored::import_candidates;
use super::roles::{resolve_target_roles, RoleRequest};
use super::{ImportRow, Status};
use crate::codebase::dependencies::extract::{ExtractedImport, ImportKind};
use crate::codebase::ts_resolver::{ImportResolver, VisiblePathLookup};
use crate::codebase::ts_source::{facts::TsFileFacts, SourceStore};
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use std::path::Path;

pub(super) fn kind_str(kind: ImportKind) -> &'static str {
    match kind {
        ImportKind::Static => "static",
        ImportKind::Type => "type",
        ImportKind::Dynamic => "dynamic",
        ImportKind::Require => "require",
        ImportKind::RequireResolve => "require-resolve",
    }
}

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
) -> ImportRow {
    if imp.computed {
        return ImportRow {
            specifier: source.to_owned(),
            kind: kind_str(imp.kind),
            status: Status::Unresolved,
            resolved: None,
            compiler_target: None,
            runtime_target: None,
            computed: true,
            ignored_by: None,
            candidates: Vec::new(),
        };
    }
    let specifier = imp.specifier.as_str();
    let equals_index = index.checked_sub(importer.facts.imports.len());
    let equals = equals_index.is_some();
    let ambient = equals_index.is_some_and(|index| {
        importer
            .facts
            .namespaces
            .ambient_import_equals
            .contains(&index)
    });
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
    let classification = if types.is_some() || declaration_require {
        resolver.classify_type_require(specifier, importer.file, conditions, workspace, visible)
    } else {
        resolver.classify_import(specifier, importer.file, workspace, visible, operation)
    };
    // An alias with a file comes before a workspace package of the same name.
    // Workspace targets use the graph's visible projection.
    let answers = |path: &&Path| !is_declaration_file(path) || erased;
    // A declaration file answers only an erased import, so a value load whose
    // TypeScript target is a declaration still needs the runtime entry that
    // carries the implementation. The fallback cannot leak a mode-inconsistent
    // answer: it fires only when TypeScript resolution did select the package.
    let typescript_owned = erased || matches!(imp.kind, ImportKind::Static | ImportKind::Type);
    let selected = classification.resolver_path();
    let runtime = classification.workspace_path().filter(answers);
    let target_path = if !classification.typescript_workspace_checked() {
        selected.filter(answers).or(runtime)
    } else if typescript_owned {
        selected.and_then(|path| Some(path).filter(answers).or(runtime))
    } else {
        runtime
    };
    let ambiguous_export = erased
        && !ambient
        && imp.kind != ImportKind::Type
        && !is_declaration_file(importer.file)
        && importer.facts.erased_imports.exported_alias(specifier)
        && target_path.is_some_and(is_declaration_file);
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
    } else if resolver.matches_alias(specifier)
        && !is_provided_without_alias(specifier, importer.file, workspace, importer.sources)
    {
        Status::Unresolved
    } else {
        Status::External
    };
    let candidates = if status == Status::Unresolved {
        import_candidates(
            resolver,
            (specifier, operation, conditions),
            erased,
            importer.file,
            importer.root,
            workspace,
            visible,
        )
    } else {
        Vec::new()
    };
    let roles = resolve_target_roles(RoleRequest {
        specifier,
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
    }
}

/// Keep the declaration form separate from its reported kind. An ordinary
/// require call can never be elided just because an alias uses the same path.
pub(super) fn import_rows(
    importer: Importer<'_>,
    resolver: &ImportResolver,
    workspace: &IndexedWorkspaceMap,
    visible: &dyn VisiblePathLookup,
) -> Vec<ImportRow> {
    let row = |imp: &ExtractedImport, source: &str, index| {
        classify(imp, index, source, importer, resolver, workspace, visible)
    };
    let mut rows = Vec::new();
    for (index, (imp, source)) in importer.facts.imports_with_source().enumerate() {
        rows.push(row(imp, source, index));
        if let Some(type_import) = imp.mixed_type_operation() {
            rows.push(row(&type_import, source, index));
        }
    }
    for (index, imp) in importer.facts.namespaces.import_equals.iter().enumerate() {
        rows.push(row(
            imp,
            &imp.specifier,
            importer.facts.imports.len() + index,
        ));
    }
    rows
}
