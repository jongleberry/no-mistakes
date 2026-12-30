// Declaration files emit no runtime import. Keep the syntax edge, but
// resolve its local target just like an explicit type import.
pub(super) fn local_load(importer: &Path, kind: ImportKind) -> ImportKind {
    if kind == ImportKind::Static && super::is_declaration_path(importer) {
        ImportKind::Type
    } else {
        kind
    }
}

impl ImportClassification {
    pub(super) fn with_local_target(
        mut self,
        resolver: &dyn ImportResolverFacade,
        kind: ImportKind,
    ) -> Self {
        // Workspace resolution already probed declarations. An explicit
        // typesVersions redirect must survive even beside a declaration.
        if !self.typescript_workspace_checked {
            self.resolver_target = local_target(resolver, self.resolver_target, kind);
        }
        self
    }
}

fn local_declaration_candidates(target: &Path) -> Option<&'static [&'static str]> {
    match target.extension().and_then(|ext| ext.to_str()) {
        Some("js") => Some(&["d.ts"]),
        Some("jsx") => Some(&["tsx", "ts", "d.ts"]),
        Some("mjs") => Some(&["d.mts"]),
        Some("cjs") => Some(&["d.cts"]),
        _ => None,
    }
}

/// Return the sibling declaration or source file TypeScript reads for a local
/// JS/JSX module target when one is visible, otherwise `target`.
pub fn compiler_local_target(target: &Path, visible: &dyn VisiblePathLookup) -> PathBuf {
    compiler_sibling(target, visible).unwrap_or_else(|| target.to_path_buf())
}

impl ImportClassification {
    /// A workspace export already selected its compiler file. Only local
    /// module resolution can add a sibling to the resolved implementation.
    pub fn local_compiler_sibling(
        &self,
        specifier: &str,
        kind: ImportKind,
        visible: &dyn VisiblePathLookup,
    ) -> Option<PathBuf> {
        if self.typescript_workspace_checked || kind == ImportKind::RequireResolve {
            return None;
        }
        let target = self.resolver_path()?;
        if super::is_stripped_query_or_fragment(specifier, target) {
            return None;
        }
        compiler_sibling(target, visible)
    }
}

fn compiler_sibling(target: &Path, visible: &dyn VisiblePathLookup) -> Option<PathBuf> {
    if let Some(candidates) = local_declaration_candidates(target) {
        for extension in candidates {
            let candidate = target.with_extension(extension);
            if let Some(found) = visible.visible_alias(&candidate) {
                return Some(found);
            }
        }
    }
    None
}

fn local_target(
    resolver: &(impl ImportResolverFacade + ?Sized),
    target: Option<PathBuf>,
    kind: ImportKind,
) -> Option<PathBuf> {
    let target = target?;
    if kind == ImportKind::Type {
        let Some(candidates) = local_declaration_candidates(&target) else {
            return Some(target);
        };
        for extension in candidates {
            let candidate = target.with_extension(extension);
            if resolver.visible_files().map_or_else(
                || candidate.is_file(),
                |files| files.contains_visible(&candidate),
            ) {
                return Some(candidate);
            }
        }
    }
    Some(target)
}
