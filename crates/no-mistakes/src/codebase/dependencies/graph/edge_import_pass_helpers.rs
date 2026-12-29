fn import_target_for(
    resolved: Option<&Path>,
    classification: &crate::codebase::ts_resolver::ImportClassification,
    import_lookup: &dyn ImportResolution,
    importer: &Path,
    specifier: &str,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    graph_files: &GraphFiles,
) -> ImportTarget {
    if let Some(target) = resolved {
        return ImportTarget::File(target.to_path_buf());
    }
    // Legacy workspace classifications keep their visible package file here.
    // Once the TypeScript package projection ran, the runtime entry stays in
    // `workspace_entry` instead of becoming the ordinary target.
    if !classification.typescript_workspace_checked() {
        if let Some(target) = classification
            .workspace_path()
            .and_then(|target| graph_files.visible_path(target))
        {
            return ImportTarget::File(target.to_path_buf());
        }
    }
    if let Some(asset) = existing_relative_asset(importer, specifier) {
        return ImportTarget::File(asset);
    }
    if specifier_is_project(import_lookup, importer, specifier, classification, workspace) {
        ImportTarget::Unresolved
    } else {
        ImportTarget::External
    }
}

fn existing_relative_asset(importer: &Path, specifier: &str) -> Option<PathBuf> {
    let path_part = specifier.split(['?', '#']).next().unwrap_or(specifier);
    if !(path_part.starts_with("./") || path_part.starts_with("../")) {
        return None;
    }
    let candidate =
        crate::codebase::ts_resolver::normalize_path(&importer.parent()?.join(path_part));
    (!is_indexable(&candidate) && candidate.is_file()).then_some(candidate)
}

fn specifier_is_project(
    resolver: &dyn ImportResolution,
    importer: &Path,
    specifier: &str,
    classification: &crate::codebase::ts_resolver::ImportClassification,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
) -> bool {
    specifier_is_local(specifier)
        || resolver.matches_paths_alias(specifier, importer)
        || classification.workspace_path().is_some()
        || workspace.recognizes_specifier_from(specifier, importer)
}

fn specifier_is_local(specifier: &str) -> bool {
    specifier.starts_with(['.', '/', '#', '\\']) || specifier_has_drive(specifier)
}

fn specifier_has_drive(specifier: &str) -> bool {
    let bytes = specifier.as_bytes();
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'/' || bytes[2] == b'\\')
}

fn resolved_import_path<'a>(
    kind: EdgeKind,
    classification: &crate::codebase::ts_resolver::ImportClassification,
    imp: &ExtractedImport,
    graph_files: &'a GraphFiles,
) -> Option<&'a Path> {
    if classification.typescript_workspace_checked() {
        // Workspace package projections produce WorkspaceImport edges in the
        // workspace pass. Dynamic and unproven loads have no such edge, so they
        // keep the runner-shaped target here.
        if kind == EdgeKind::RequireResolve || keeps_workspace_target(kind, imp.kind) {
            return classification
                .workspace_path()
                .and_then(|target| graph_files.visible_path(target));
        }
        return None;
    }
    if kind == EdgeKind::RequireResolve {
        return classification
            .preferred_path()
            .and_then(|target| graph_files.visible_path(target));
    }
    classification
        .resolver_path()
        .and_then(|target| graph_files.visible_path(target))
        // Workspace exports may resolve through an invisible node_modules symlink.
        // Keep the kind of a dynamic import or a conditional `require()` while using
        // the prepared visible target.
        .or_else(|| {
            keeps_workspace_target(kind, imp.kind)
                .then(|| {
                    classification
                        .workspace_path()
                        .and_then(|target| graph_files.visible_path(target))
                })
                .flatten()
        })
}

/// `workspace` edges do not say whether the load is proven, so an unproven
/// `require()` keeps its own kind for a workspace target.
fn keeps_workspace_target(kind: EdgeKind, import: ImportKind) -> bool {
    import == ImportKind::Dynamic || kind == EdgeKind::ConditionalRequire
}

/// `asset` edges carry no condition either, so an unproven load of a JSON or
/// other asset file keeps its conditional kind.
fn links_target(kind: EdgeKind, target: &Path) -> bool {
    is_indexable(target)
        || (kind == EdgeKind::TypeImport && target.extension().is_some_and(|ext| ext == "json"))
        || matches!(
            kind,
            EdgeKind::RequireResolve
                | EdgeKind::ConditionalRequire
                | EdgeKind::ConditionalDynamicImport
        )
}

fn import_edge(
    interner: &PathInterner,
    path: &Path,
    kind: EdgeKind,
    imp: &ExtractedImport,
    resolved: Option<&Path>,
    classification: &crate::codebase::ts_resolver::ImportClassification,
) -> Option<Edge> {
    if let Some(target) = resolved {
        return links_target(kind, target).then(|| {
            (
                NodeId::file_in(interner, path),
                NodeId::file_in(interner, target),
                kind,
            )
        });
    }
    if classification.is_unresolved_external() {
        return bare_module_node_in(interner, &imp.specifier)
            .map(|module| (NodeId::file_in(interner, path), module, kind));
    }
    None
}

struct FileImportPass {
    importer: PathBuf,
    edges: Vec<Edge>,
    possible_edges: Vec<Edge>,
    targets: Vec<RecordedImportTarget>,
    template_prefixes: Vec<(String, TemplatePrefixTarget)>,
}

// Graph targets may include fallback conditions or aliases. Only a matching
// literal root export proves a package path for JSON reader exclusion.
fn literal_require_export(
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    specifier: &str,
    target: &ImportTarget,
) -> bool {
    let ImportTarget::File(path) = target else {
        return false;
    };
    let Some(package) = workspace.package_by_name(specifier) else {
        return false;
    };
    let Some(exports) = package.exports.as_ref() else {
        return false;
    };
    let root = exports.get(".").unwrap_or(exports);
    let entry = match root.as_object() {
        // A custom condition before require may win at runtime. Once a
        // literal require wins, later conditions cannot change the result.
        Some(map) => map
            .iter()
            .find(|(key, _)| *key != "import")
            .and_then(|(key, value)| {
                if key == "require" {
                    value.as_str()
                } else {
                    None
                }
            }),
        _ => root.as_str(),
    };
    entry
        .and_then(|s| s.strip_prefix("./"))
        .is_some_and(|relative| {
            !relative.contains(['%', '?', '#', '\\']) && package.dir.join(relative) == *path
        })
}

include!("edge_workspace_target.rs");
include!("edge_record_target.rs");
