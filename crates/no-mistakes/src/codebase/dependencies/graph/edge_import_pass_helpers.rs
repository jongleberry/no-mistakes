#[expect(clippy::too_many_arguments, reason = "borrowed graph import pass inputs")]
fn import_target_for(
    resolved: Option<&Path>,
    classification: &crate::codebase::ts_resolver::ImportClassification,
    import_lookup: &dyn ImportResolution,
    importer: &Path,
    specifier: &str,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    graph_files: &GraphFiles,
    interner: &PathInterner,
) -> ImportTarget<Arc<Path>> {
    if let Some(target) = resolved {
        return ImportTarget::File(interner.intern_path(target));
    }
    // Legacy workspace classifications keep their visible package file here.
    // Once the TypeScript package projection ran, the runtime entry stays in
    // `workspace_entry` instead of becoming the ordinary target.
    if !classification.typescript_workspace_checked() {
        if let Some(target) = classification
            .workspace_path()
            .and_then(|target| graph_files.visible_path(target))
        {
            return ImportTarget::File(interner.intern_path(target));
        }
    }
    if let Some(asset) = existing_relative_asset(importer, specifier) {
        return ImportTarget::File(interner.intern_path(asset));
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

fn raw_import_candidates<'a>(
    kind: EdgeKind,
    classification: &'a crate::codebase::ts_resolver::ImportClassification,
    imp: &ExtractedImport,
) -> (Option<&'a Path>, Option<&'a Path>) {
    if classification.typescript_workspace_checked() {
        // Split entries are emitted together by the import pass.
        if classification.additional_runtime_path(imp.kind).is_some() {
            return (classification.resolver_path(), None);
        }
        if kind == EdgeKind::RequireResolve || keeps_workspace_target(kind, imp.kind) {
            return (classification.workspace_path(), None);
        }
        return (None, None);
    }
    if kind == EdgeKind::RequireResolve {
        return (classification.preferred_path(), None);
    }
    let fallback = keeps_workspace_target(kind, imp.kind)
        .then(|| classification.workspace_path())
        .flatten();
    (classification.resolver_path(), fallback)
}

fn resolved_import_path<'a>(
    kind: EdgeKind,
    classification: &crate::codebase::ts_resolver::ImportClassification,
    imp: &ExtractedImport,
    graph_files: &'a GraphFiles,
) -> Option<&'a Path> {
    let (primary, fallback) = raw_import_candidates(kind, classification, imp);
    primary
        .and_then(|t| graph_files.visible_path(t))
        .or_else(|| fallback.and_then(|t| graph_files.visible_path(t)))
}

fn resolved_import_edge_targets<'a>(
    kind: EdgeKind,
    classification: &crate::codebase::ts_resolver::ImportClassification,
    imp: &ExtractedImport,
    graph_files: &'a GraphFiles,
) -> Option<Vec<&'a Path>> {
    let (primary, fallback) = raw_import_candidates(kind, classification, imp);
    let extra = classification.additional_runtime_path(imp.kind);
    if primary.is_none() && fallback.is_none() && extra.is_none() {
        return None;
    }
    let mut targets = primary.map_or_else(Vec::new, |path| graph_files.visible_paths(path));
    if targets.is_empty() {
        targets = fallback.map_or_else(Vec::new, |path| graph_files.visible_paths(path));
    }
    if let Some(path) = extra {
        targets.extend(graph_files.visible_paths(path));
    }
    Some(targets)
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

struct FileImportPass {
    importer: PathBuf,
    edges: Vec<Edge>,
    edge_roles: EdgeRoles,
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
            !relative.contains(['%', '?', '#', '\\']) && package.dir.join(relative).as_path() == path.as_ref()
        })
}

include!("edge_import_roles.rs");
include!("edge_workspace_target.rs");
include!("edge_record_target.rs");
