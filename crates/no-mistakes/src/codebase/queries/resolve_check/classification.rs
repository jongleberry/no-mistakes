use super::ignored::import_candidates;
use super::{ImportRow, Status};
use crate::codebase::dependencies::extract::{ExtractedImport, ImportKind};
use crate::codebase::ts_resolver::ImportResolver;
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

/// Declaration files only satisfy type-only references because they do not
/// emit a runtime module.
fn is_declaration_file(path: &Path) -> bool {
    let bytes = path.as_os_str().as_encoded_bytes();
    bytes.ends_with(b".d.ts") || bytes.ends_with(b".d.mts") || bytes.ends_with(b".d.cts")
}

pub(super) fn classify(
    imp: &ExtractedImport,
    target: &super::super::shared::Target,
    resolver: &ImportResolver,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    node_mode: bool,
) -> ImportRow {
    classify_for_importer(
        imp,
        &target.abs_file,
        &target.root,
        resolver,
        workspace,
        target.visible_files(),
        node_mode,
    )
}

fn classify_for_importer(
    imp: &ExtractedImport,
    importing_file: &Path,
    root: &Path,
    resolver: &ImportResolver,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    visible: &dyn crate::codebase::ts_resolver::VisiblePathLookup,
    node_mode: bool,
) -> ImportRow {
    if imp.computed {
        return ImportRow {
            specifier: imp.specifier.clone(),
            kind: kind_str(imp.kind),
            status: Status::Unresolved,
            resolved: None,
            computed: true,
            ignored_by: None,
            candidates: Vec::new(),
        };
    }
    let operation = if node_mode && imp.kind == ImportKind::Static {
        crate::codebase::ts_resolver::node_static_import_kind(workspace, importing_file)
    } else {
        imp.kind
    };
    let classification = resolver.classify_import(
        &imp.specifier,
        importing_file,
        workspace,
        visible,
        operation,
    );
    // A configured alias remains authoritative even when its spelling overlaps
    // a workspace package. Workspace targets use the graph's visible projection.
    let target_path = classification
        .resolver_path()
        .or_else(|| {
            (!resolver.matches_alias(&imp.specifier))
                .then(|| classification.workspace_path())
                .flatten()
        })
        .filter(|path| imp.kind == ImportKind::Type || !is_declaration_file(path));
    let status = if target_path.is_some() {
        Status::Resolved
    } else if imp.specifier.starts_with('.')
        || resolver.matches_alias(&imp.specifier)
        || (workspace.recognizes_specifier_from(&imp.specifier, importing_file)
            && !workspace.imports_external_package(
                &imp.specifier,
                importing_file,
                operation.into(),
            ))
    {
        Status::Unresolved
    } else {
        Status::External
    };
    let candidates = if status == Status::Unresolved {
        import_candidates(
            resolver,
            (&imp.specifier, operation),
            importing_file,
            root,
            workspace,
            visible,
        )
    } else {
        Vec::new()
    };
    ImportRow {
        specifier: imp.specifier.clone(),
        kind: kind_str(imp.kind),
        status,
        resolved: target_path.map(|path| super::super::shared::rel_str(path, root)),
        computed: false,
        ignored_by: None,
        candidates,
    }
}

/// Classify the static operation and, for a mixed inline declaration, its
/// synthetic type operation in deterministic source order.
pub(super) fn classify_resolution_operations(
    imp: &ExtractedImport,
    mut classify: impl FnMut(&ExtractedImport) -> ImportRow,
) -> Vec<ImportRow> {
    let mut rows = vec![classify(imp)];
    if let Some(type_import) = imp.mixed_type_operation() {
        rows.push(classify(&type_import));
    }
    rows
}

/// Classify imports from facts already collected by a prepared project
/// analysis. The resolver matches the standalone resolve-check resolver for
/// this importer, preserving local/alias precedence and workspace visibility.
pub(super) fn classify_prepared(
    imp: &ExtractedImport,
    importing_file: &Path,
    root: &Path,
    resolver: &ImportResolver,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    visible: &dyn crate::codebase::ts_resolver::VisiblePathLookup,
    node_mode: bool,
) -> ImportRow {
    classify_for_importer(
        imp,
        importing_file,
        root,
        resolver,
        workspace,
        visible,
        node_mode,
    )
}

/// Rows for `import.meta.glob` alias patterns or bases that no tsconfig path
/// names. A resolvable alias glob is an ordinary import and gets no row.
pub(super) fn unresolved_glob_alias_rows(
    globs: &[no_mistakes_ts_facts::extract::ImportMetaGlob],
    resolver: &ImportResolver,
) -> Vec<ImportRow> {
    // The visitor reaches a call twice, so one call's inputs can repeat in
    // order (`a, b, a, b`); deduplicate by `(line, input)` while keeping order.
    let mut seen = crate::fx::fx_set();
    globs
        .iter()
        .flat_map(|glob| {
            glob.alias_inputs
                .iter()
                .map(move |input| (glob.line, input))
        })
        .filter(|(_, input)| !resolver.matches_alias(input.strip_prefix('!').unwrap_or(input)))
        .filter(|(line, input)| seen.insert((*line, input.as_str())))
        .map(|(_, input)| ImportRow {
            specifier: input.clone(),
            kind: kind_str(ImportKind::Dynamic),
            status: Status::Unresolved,
            resolved: None,
            computed: true,
            ignored_by: None,
            candidates: Vec::new(),
        })
        .collect()
}

#[cfg(test)]
#[path = "classification_tests.rs"]
mod classification_tests;
