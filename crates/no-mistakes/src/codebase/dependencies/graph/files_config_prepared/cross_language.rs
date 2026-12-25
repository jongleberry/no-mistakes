impl PreparedGraphConfig {
    /// True when HTTP or route-consistency edges let TS/JS code read routes
    /// defined by a configured backend language.
    pub(crate) fn ts_reads_native_routes(&self) -> bool {
        self.options.as_ref().is_some_and(|options| {
            (http_facts_configured(options) || route_ref_facts_configured(options))
                && (has_native_http_routes(options)
                    || !config_is_empty(&lang_config_from_options(options)))
        })
    }

    /// Enqueue and worker glob lists when cross-file queue edges are configured.
    pub(crate) fn queue_link_globs(&self) -> Option<(&[String], &[String])> {
        let options = self.options.as_ref()?;
        (!options.queue_enqueues.is_empty() && !options.queue_workers.is_empty())
            .then_some((&options.queue_enqueues, &options.queue_workers))
    }

    /// True when `path` can serve a TS/JS server route that a backend HTTP
    /// client could call.
    pub(crate) fn is_ts_route_file(&self, root: &Path, path: &Path) -> bool {
        self.options.as_ref().is_some_and(|options| {
            let rel = path.strip_prefix(root).unwrap_or(path);
            let rel_slash = no_mistakes_invocation::RepoPath::slash_os_display(rel);
            let is_project_route = options
                .project_route_globset
                .as_ref()
                .is_some_and(|globs| globs.is_match(rel_slash.as_str()));
            let is_backend_route = resolved_backend_register_object(options).is_some()
                && resolved_backend_pattern(options)
                    .and_then(|pattern| compile_graph_glob(&pattern))
                    .is_some_and(|globs| globs.is_match(rel_slash.as_str()));
            let is_next_route = !options.route.frontend_root.is_empty()
                && path.starts_with(no_mistakes_invocation::RepoPath::resolve_os_path(
                    root,
                    &options.route.frontend_root,
                ))
                && path.file_stem().and_then(|stem| stem.to_str()) == Some("route");
            is_project_route || is_backend_route || is_next_route
        })
    }
}
