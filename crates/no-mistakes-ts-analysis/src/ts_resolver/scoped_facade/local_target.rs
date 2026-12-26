impl ImportClassification {
    pub(super) fn with_local_target(
        mut self,
        resolver: &dyn ImportResolverFacade,
        kind: ImportKind,
    ) -> Self {
        self.resolver_target = local_target(resolver, self.resolver_target, kind);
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
        let extension = match target.extension().and_then(|ext| ext.to_str()) {
            Some("js" | "jsx") => "d.ts",
            Some("mjs") => "d.mts",
            Some("cjs") => "d.cts",
            _ => return Some(target),
        };
        let declaration = target.with_extension(extension);
        if resolver.visible_files().map_or_else(
            || declaration.is_file(),
            |files| files.contains_visible(&declaration),
        ) {
            return Some(declaration);
        }
    }
    Some(target)
}
