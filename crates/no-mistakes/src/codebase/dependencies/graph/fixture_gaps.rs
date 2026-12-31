impl DepGraph {
    /// A relative import of test may wrap base.extend. The route facts cannot
    /// prove the exported initializer, so only a Playwright plan follows it.
    pub(crate) fn link_fixture_gaps(&mut self, facts: &dyn TsFactLookup, changed: &[PathBuf]) {
        use crate::codebase::ts_source::relative_slash_path;
        let omitted: BTreeSet<_> = self
            .route_omissions()
            .iter()
            .flat_map(|gap| &gap.affected_files)
            .collect();
        let targets: Vec<_> = changed
            .iter()
            .filter(|file| {
                facts
                    .get_ts_facts(file)
                    .and_then(|f| f.server_routes.as_ref())
                    .is_some_and(|server| !server.routes.is_empty())
                    || omitted.contains(&relative_slash_path(&self.root, file))
            })
            .collect();
        if targets.is_empty() {
            return;
        }
        let Some(specs) = facts.get_playwright_test_files(None) else {
            return;
        };
        let affected_files: BTreeSet<_> = targets
            .iter()
            .map(|target| relative_slash_path(&self.root, target))
            .collect();
        let mut edges = Vec::new();
        for spec in specs.iter() {
            let Some(file) = facts.get_ts_facts(&spec.path) else {
                continue;
            };
            let Some(binding) = file
                .route_helper_imports
                .iter()
                .find(|binding| binding.imported == "test" && binding.source.starts_with('.'))
            else {
                continue;
            };
            let line = file
                .imports
                .iter()
                .find(|import| import.specifier == binding.source)
                .map_or(1, |import| import.line as usize);
            self.route_gaps.omissions.push(crate::server_routes::Diagnostic {
                severity: crate::server_routes::Severity::Warning,
                file: relative_slash_path(&self.root, &spec.path),
                line,
                message: format!("Cannot verify the Playwright fixture binding imported from {}. Use a direct @playwright/test import when no custom fixtures are needed.", binding.source),
                affected_files: affected_files.clone(),
            });
            for target in &targets {
                edges.push((
                    NodeId::file(&spec.path),
                    NodeId::file(target),
                    EdgeKind::RouteRef,
                ));
            }
        }
        self.append_canonical_edges(edges);
    }
}
