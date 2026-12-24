impl SkippedResolver<'_> {
    /// Whether the second step can find a candidate for `specifier`. A wrong
    /// yes costs a resolution; a wrong no loses a link, so doubt means yes.
    fn may_name_candidate(
        &self,
        specifier: &str,
        importing_file: &Path,
        workspace: Option<&crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
    ) -> bool {
        if specifier.starts_with('.') || specifier.starts_with('/') {
            let directory = importing_file.parent().unwrap_or(importing_file);
            let end = specifier.find(['?', '#']).unwrap_or(specifier.len());
            let target = crate::codebase::ts_resolver::normalize_path(
                &directory.join(&specifier[..end]),
            );
            // Without its extension, so that `./a.js` can name `a.ts`.
            let prefix = match target.extension().and_then(|extension| extension.to_str()) {
                Some("js" | "jsx" | "mjs" | "cjs") => target.with_extension(""),
                _ => target,
            };
            return !paths_with_prefix(self.reachable.skipped_candidates(), &prefix).is_empty();
        }
        specifier.starts_with('#')
            || self.base_url_applies(importing_file)
            || self.resolver.matches_paths_alias(specifier, importing_file)
            || workspace.is_some_and(|workspace| {
                crate::codebase::workspace_resolution::package_name_and_subpath(specifier)
                    .is_some_and(|(name, _)| {
                        workspace.package_by_name(&name).is_some()
                            || workspace
                                .nearest_package(importing_file)
                                .is_some_and(|package| package.name == name)
                    })
            })
    }

    fn base_url_applies(&self, importing_file: &Path) -> bool {
        self.tsconfig.base_url.is_some()
            || self
                .catalog
                .is_some_and(|catalog| catalog.config_for(importing_file).base_url.is_some())
    }
}
