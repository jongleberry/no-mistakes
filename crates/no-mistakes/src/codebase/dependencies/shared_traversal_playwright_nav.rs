impl SharedTraversalContext {
    /// Collect Playwright navigation facts for specs and their static import
    /// closure before the remaining non-spec files are collected, so each
    /// navigation file is parsed once instead of lazily re-parsed while
    /// building route edges.
    fn collect_playwright_navigation_closure(
        &mut self,
        remaining: &mut Vec<PathBuf>,
        sources: &std::sync::Arc<crate::codebase::ts_source::SourceStore>,
    ) {
        use rayon::prelude::*;

        if !self.build_plan.playwright_routes || !self.prepared_graph.navigation_closure() {
            return;
        }
        let Ok(Some(playwright)) = self.prepared_graph.scoped_playwright_fact_plan(
            &self.root,
            &self.tsconfig,
            self.dataset.visible_paths(),
            Some(&self.tsconfig_catalog),
        ) else {
            return;
        };
        if playwright.paths().next().is_none() {
            return;
        }
        let Some(resolution) = playwright.module_resolution() else {
            return;
        };
        let mut remaining_set: crate::fx::PathSet = remaining.iter().cloned().collect();
        let mut nav_plan = self.fact_plan;
        nav_plan.playwright_navigation = true;
        nav_plan.imports = true;
        let facts_map = self.facts.get_or_insert_with(|| {
            crate::codebase::ts_source::facts::TsFactMap::from_iter_with_plan(
                std::iter::empty(),
                self.fact_plan,
            )
        });
        let mut frontier: Vec<PathBuf> = playwright.paths().cloned().collect();
        let mut seen: crate::fx::PathSet = frontier.iter().cloned().collect();
        while !frontier.is_empty() && crate::invocation::check_timeout().is_ok() {
            let wave: Vec<PathBuf> = frontier
                .iter()
                .filter(|path| remaining_set.remove(*path))
                .cloned()
                .collect();
            if !wave.is_empty() {
                let collected = crate::codebase::ts_source::facts::collect_ts_facts_with_context_sources_and_session(
                    &self.session,
                    &wave,
                    nav_plan,
                    &self.fact_context,
                    sources,
                );
                facts_map.extend(collected);
            }
            let per_file: Vec<Vec<PathBuf>> = frontier
                .par_iter()
                .map(|file| {
                    let Some(ts_facts) = facts_map.get(file) else {
                        return Vec::new();
                    };
                    let mut seen_specs = crate::fx::fx_set();
                    let mut targets = Vec::new();
                    let specifiers = graph::module_references(ts_facts)
                        .filter(|imp| !imp.computed)
                        .map(|imp| imp.specifier.as_str())
                        .chain(ts_facts.star_reexport_specifiers.iter().map(String::as_str));
                    for specifier in specifiers {
                        if matches!(specifier, "@playwright/test" | "playwright/test")
                            || !seen_specs.insert(specifier)
                        {
                            continue;
                        }
                        if let Some(target) = resolution.support_path(specifier, file) {
                            targets.push(target);
                        }
                    }
                    targets
                })
                .collect();
            let mut next_frontier = Vec::new();
            for target in per_file.into_iter().flatten() {
                if seen.insert(target.clone())
                    && extract::is_indexable(&target)
                    && (remaining_set.contains(&target) || facts_map.contains_key(&target))
                {
                    next_frontier.push(target);
                }
            }
            crate::codebase::ts_source::sort_os_str_paths(&mut next_frontier);
            next_frontier.dedup();
            frontier = next_frontier;
        }
        remaining.retain(|path| remaining_set.contains(path));
    }
}
