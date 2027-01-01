impl PreparedScope {
    /// Ordinary call-site projections need the canonical graph, but building it
    /// while sibling scopes are still installing their batch facts would make a
    /// later fact invalidation evict the shared cache entry. Materialize these
    /// projections only after every scope has installed its facts.
    fn materialize_ordinary_call_sites(&mut self) -> Result<()> {
        let Some(calls) = self.ordinary_call_plan.take() else {
            return Ok(());
        };
        let materialized = if self.traversal.build_plan().calls {
            let graph = self.traversal.graph_shared()?;
            calls.materialize(
                self.traversal.prepared_facts(),
                Some((
                    self.traversal.graph_files(),
                    self.traversal.tsconfig_catalog(),
                    graph,
                )),
            )?
        } else {
            calls.materialize(self.traversal.prepared_facts(), None)?
        };
        self.ordinary_calls = Some(materialized);
        Ok(())
    }

    /// Canonical check graphs are seeded only after every sibling scope has
    /// materialized. Earlier fact invalidation can then no longer evict a
    /// graph shared between the covering and legacy resolver scopes.
    fn seed_shared_check_canonical_graph(&mut self) -> Result<()> {
        let Some(plan) = self.check_graph_plan else {
            return Ok(());
        };
        let graph_facts = self.facts.graph_view_with_supplemental(&self.symbol_facts);
        self.traversal
            .prepare_canonical_graph_with_check_facts(&graph_facts)?;
        // Rules may read the graph without an edge filter, so symbol nodes or
        // calls of another report, in this scope or its sibling, must not
        // reach them.
        let split_for_jsdoc = self.traversal.build_plan().jsdoc_imports
            && !plan.jsdoc_imports
            && graph_facts.ts.values().any(|f| f.ts.has_jsdoc_imports());
        let graph = if self.traversal.build_plan().adds_opt_in_projection(plan) || split_for_jsdoc {
            self.traversal.graph_with_check_facts(plan, &graph_facts)?
        } else {
            self.traversal.graph_shared()?
        };
        self.check_graph = Some(graph);
        Ok(())
    }
}
