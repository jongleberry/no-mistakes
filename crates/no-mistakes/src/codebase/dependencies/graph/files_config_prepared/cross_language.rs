impl PreparedGraphConfig {
    /// True when HTTP or route-consistency edges let TS/JS code read routes
    /// defined by a configured backend language.
    #[doc(hidden)]
    pub fn ts_reads_native_routes(&self) -> bool {
        self.options.as_ref().is_some_and(|options| {
            (http_facts_configured(options) || route_ref_facts_configured(options))
                && (has_native_http_routes(options)
                    || !config_is_empty(&lang_config_from_options(options)))
        })
    }

    /// Enqueue and worker glob lists when cross-file queue edges are configured.
    #[doc(hidden)]
    pub fn queue_link_globs(&self) -> Option<(&[String], &[String])> {
        let options = self.options.as_ref()?;
        (!options.queue_enqueues.is_empty() && !options.queue_workers.is_empty())
            .then_some((&options.queue_enqueues, &options.queue_workers))
    }

    /// True when any path in `paths` can serve a TS/JS server route that a
    /// backend HTTP client could call. Compiles the route matcher once before
    /// scanning `paths`.
    #[doc(hidden)]
    pub fn any_ts_route_file<'a>(
        &self,
        root: &Path,
        paths: impl IntoIterator<Item = &'a Path>,
    ) -> bool {
        let Some(options) = self.options.as_ref() else {
            return false;
        };
        let project_routes = options.project_route_globset.as_ref();
        let backend_routes = resolved_backend_register_object(options)
            .and_then(|_| resolved_backend_pattern(options))
            .and_then(|pattern| compile_graph_glob(&pattern));
        let next_frontend_root = (!options.route.frontend_root.is_empty()).then(|| {
            no_mistakes_invocation::RepoPath::resolve_os_path(root, &options.route.frontend_root)
        });
        if project_routes.is_none() && backend_routes.is_none() && next_frontend_root.is_none() {
            return false;
        }
        paths.into_iter().any(|path| {
            let is_next_route = next_frontend_root.as_ref().is_some_and(|frontend_root| {
                path.starts_with(frontend_root)
                    && path.file_stem().and_then(|stem| stem.to_str()) == Some("route")
            });
            if is_next_route {
                return true;
            }
            if project_routes.is_none() && backend_routes.is_none() {
                return false;
            }
            let rel = path.strip_prefix(root).unwrap_or(path);
            let rel_slash = no_mistakes_invocation::RepoPath::slash_os_display(rel);
            project_routes.is_some_and(|globs| globs.is_match(rel_slash.as_str()))
                || backend_routes
                    .as_ref()
                    .is_some_and(|globs| globs.is_match(rel_slash.as_str()))
        })
    }
}
