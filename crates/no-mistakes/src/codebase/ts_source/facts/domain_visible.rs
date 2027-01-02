pub(crate) struct ServerRouteFactFilter {
    glob: GlobSet,
    test_filter: Option<crate::codebase::testing_analysis::test_filter::TestFileFilter>,
}

impl std::fmt::Debug for ServerRouteFactFilter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServerRouteFactFilter")
            .field("test_filter", &self.test_filter.is_some())
            .finish_non_exhaustive()
    }
}

impl ServerRouteFactFilter {
    pub(crate) fn new(
        glob: GlobSet,
        test_filter: Option<crate::codebase::testing_analysis::test_filter::TestFileFilter>,
    ) -> Self {
        Self { glob, test_filter }
    }

    fn is_match(&self, root: &Path, path: &Path) -> bool {
        path.strip_prefix(root)
            .is_ok_and(|rel| self.glob.is_match(rel))
            && !self
                .test_filter
                .as_ref()
                .is_some_and(|filter| filter.is_match(root, path))
    }
}

impl TsFactContext {
    pub fn set_visible_files(&mut self, files: impl IntoIterator<Item = PathBuf>) {
        self.set_visible_file_set(
            files
                .into_iter()
                .map(|path| crate::codebase::ts_resolver::normalize_path(&path))
                .collect(),
        );
    }

    /// Install an already-normalized visible set without cloning it again.
    ///
    /// An empty set stays `Some` so scoped analyses keep an explicit empty
    /// universe instead of falling back to unrestricted filesystem resolution.
    pub fn set_visible_file_set(&mut self, files: crate::fx::PathSet) {
        self.visible_files = Some(Arc::new(files));
    }
}

impl TsFactContext {
    pub(crate) fn record_plan_observations(
        &self,
        path: &Path,
        source: &str,
        program: &oxc_ast::ast::Program<'_>,
        semantic: Option<&oxc_semantic::SemanticBuilderReturn<'_>>,
    ) {
        if let Some(index) = &self.fixture_reads {
            index.record(path, source, program, semantic);
        }
        if let (Some(index), Some(built)) = (&self.json_key_uses, semantic) {
            index.record(path, program, &built.semantic);
        }
        if let Some(collector) = &self.storybook_dead_exports {
            collector.record(path, source, program);
        }
    }

    #[doc(hidden)]
    pub fn set_fixture_reads(&mut self, reads: Option<&Arc<FixtureReadIndex>>) {
        self.fixture_reads = reads.cloned();
    }
}

impl TsFactContext {
    pub fn matches_server_route(&self, path: &Path) -> bool {
        is_filesystem_route_config(path)
            || self
                .server_route_filter
                .as_ref()
                .is_none_or(|filter| filter.is_match(&self.root, path))
    }

    pub fn matches_queue_factory(&self, path: &Path) -> bool {
        self.queue_factory_glob
            .as_ref()
            .map(|glob| self.matches_glob(path, glob))
            .unwrap_or(true)
    }

    pub fn matches_trpc_router(&self, path: &Path) -> bool {
        self.trpc_router_glob
            .as_ref()
            .is_some_and(|glob| self.matches_glob(path, glob))
    }

    pub fn matches_kafka_ts(&self, path: &Path) -> bool {
        self.kafka_ts_glob
            .as_ref()
            .is_some_and(|glob| self.matches_glob(path, glob))
    }

    pub fn matches_glob(&self, path: &Path, glob: &GlobSet) -> bool {
        path.strip_prefix(&self.root)
            .map(|rel| glob.is_match(rel))
            .unwrap_or(false)
    }
}

impl TsFactContext {
    pub(super) fn launch_facts(
        &self,
        program: &oxc_ast::ast::Program<'_>,
        source: &str,
        path: &Path,
    ) -> crate::codebase::ts_process_spawn::SpawnFacts {
        use crate::codebase::dependencies::graph::LinkedVisible;
        use crate::codebase::ts_process_spawn::extract_spawn_facts_with_probes;
        use crate::codebase::ts_resolver::VisiblePathLookup;

        // Probe the lexical entry before falling back from config directory to
        // repository root. Retain the written entry for visibility checks.
        let linked = self
            .visible_files
            .as_ref()
            .zip(self.plan_links.as_ref())
            .map(|(files, inputs)| LinkedVisible {
                ordinary: files.clone(),
                inputs: inputs.clone(),
            });
        let visible = linked
            .as_ref()
            .map(|v| v as &dyn VisiblePathLookup)
            .or_else(|| self.visible_files.as_deref().map(|files| files as _));
        let keep_probe = |path: &Path| {
            self.plan_links
                .as_ref()
                .is_some_and(|links| path.ancestors().any(|p| links.directory_links.contains(p)))
        };
        let mut facts = extract_spawn_facts_with_probes(
            program,
            source,
            path,
            &self.root,
            visible,
            &keep_probe,
        );
        if let Some(links) = &self.plan_links {
            let mut expanded = Vec::with_capacity(facts.edges.len());
            for edge in facts.edges.drain(..) {
                for entry in links.descendant_targets(&edge.entry) {
                    expanded.push(crate::codebase::ts_process_spawn::SpawnEdge {
                        entry,
                        ..edge.clone()
                    });
                }
                expanded.push(edge);
            }
            facts.edges = expanded;
        }
        facts
    }
}

fn is_filesystem_route_config(path: &Path) -> bool {
    matches!(
        path.file_name().and_then(|name| name.to_str()),
        Some(
            "svelte.config.js"
                | "svelte.config.ts"
                | "svelte.config.mjs"
                | "svelte.config.mts"
                | "astro.config.mjs"
                | "astro.config.js"
                | "astro.config.ts"
                | "astro.config.mts"
        )
    )
}
