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

fn local_target(
    resolver: &(impl ImportResolverFacade + ?Sized),
    target: Option<PathBuf>,
    kind: ImportKind,
) -> Option<PathBuf> {
    let target = target?;
    if kind == ImportKind::Type {
        let candidates: &[&str] = match target.extension().and_then(|ext| ext.to_str()) {
            Some("js") => &["d.ts"],
            Some("jsx") => &["tsx", "ts", "d.ts"],
            Some("mjs") => &["d.mts"],
            Some("cjs") => &["d.cts"],
            _ => return Some(target),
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
