fn path_matches_classification_target(
    target: &Path,
    candidate: Option<&Path>,
    visible: &dyn crate::codebase::ts_resolver::VisiblePathLookup,
) -> bool {
    candidate.is_some_and(|path| path == target || visible.visible_alias(path).as_deref() == Some(target))
}

fn is_json_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
}

struct ImportRoleContext<'a> {
    importer: &'a Path,
    import: &'a ExtractedImport,
    workspace: &'a crate::codebase::workspace_resolution::IndexedWorkspaceMap,
}

/// Shared role classifier for both canonical graph construction and lazy import
/// walks so `dependencies`, `dependents`, and `dependencies --relationship import`
/// emit identical `roles`.
fn edge_roles_for_target(
    context: ImportRoleContext<'_>,
    target: &Path,
    classification: &ImportClassification,
    visible: &dyn crate::codebase::ts_resolver::VisiblePathLookup,
) -> ImportRoles {
    let ImportRoleContext { importer, import, workspace } = context;
    let specifier = &import.specifier;
    let import_kind = import.kind;
    // A legacy fallback can keep a dependency visible without establishing
    // which declaration an unknown TypeScript version would select.
    if is_declaration_path(target)
        && workspace.version_candidates(importer, specifier).iter().any(|path| path == target)
    {
        return ImportRoles::EMPTY;
    }
    if import_kind == ImportKind::RequireResolve {
        return if is_declaration_path(target) {
            ImportRoles::EMPTY
        } else {
            ImportRoles::RUNTIME
        };
    }
    let erased = import_kind == ImportKind::Type || is_declaration_path(importer);
    if classification.typescript_workspace_checked() {
        let mut roles = ImportRoles::EMPTY;
        let compiler_match = path_matches_classification_target(
            target,
            classification.resolver_path(),
            visible,
        ) && !crate::codebase::ts_resolver::is_stripped_query_or_fragment(specifier, target);
        if compiler_match {
            roles = roles.union(ImportRoles::COMPILER);
        }
        let runtime_match = !erased
            && !is_declaration_path(target)
            && path_matches_classification_target(target, classification.workspace_path(), visible);
        if runtime_match {
            roles = roles.union(ImportRoles::RUNTIME);
        }
        return roles;
    }
    if path_matches_classification_target(target, classification.resolver_path(), visible) {
        if crate::codebase::ts_resolver::is_stripped_query_or_fragment(specifier, target) {
            return ImportRoles::EMPTY;
        }
        if !is_indexable(target) {
            if is_json_path(target) {
                return if erased {
                    ImportRoles::COMPILER
                } else {
                    ImportRoles::RUNTIME
                };
            }
            return ImportRoles::EMPTY;
        }
        if erased || is_declaration_path(target) {
            return ImportRoles::COMPILER;
        }
        if crate::codebase::ts_resolver::compiler_local_target(target, visible) == target {
            return ImportRoles::BOTH;
        }
        return ImportRoles::RUNTIME;
    }
    if erased {
        ImportRoles::COMPILER
    } else if !is_declaration_path(target) {
        ImportRoles::RUNTIME
    } else {
        ImportRoles::EMPTY
    }
}

fn record_pass_edge_role(
    roles: &mut EdgeRoles,
    edge: &Edge,
    context: ImportRoleContext<'_>,
    target: Option<&Path>,
    classification: &ImportClassification,
    visible: &dyn crate::codebase::ts_resolver::VisiblePathLookup,
) {
    let Some(target) = target else {
        return;
    };
    let role = edge_roles_for_target(
        context,
        target,
        classification,
        visible,
    );
    merge_edge_role(roles, &edge.0, &edge.1, edge.2, role);
}
