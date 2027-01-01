impl DepGraph {
    /// Withdraw base `module-url` resource edges only when every call site on
    /// the edge belongs to a read alias bound into a project mapper.
    fn superseded_alias_resource_edges(&self) -> Vec<CanonicalEdge<NodeId, EdgeKind>> {
        let mut by_edge: FxHashMap<(PathBuf, PathBuf), FxHashSet<usize>> = fx_map();
        for project in &self.vitest_setup_projects {
            if project.module_name_mapper.is_empty() {
                continue;
            }
            for site in &project.alias_resource_sites {
                by_edge
                    .entry((
                        crate::codebase::ts_resolver::normalize_path(&site.source),
                        crate::codebase::ts_resolver::normalize_path(&site.target),
                    ))
                    .or_default()
                    .insert(site.line);
            }
        }
        let mut removed = Vec::new();
        for ((source, target), read_lines) in by_edge {
            let Some(details) = self.resource_edge_details.get(&(source.clone(), target.clone()))
            else {
                continue;
            };
            if !details.is_empty()
                && details
                    .iter()
                    .all(|site| site.call_kind == "module-url" && read_lines.contains(&site.line))
            {
                removed.push(CanonicalEdge::new(
                    NodeId::file(source),
                    NodeId::file(target),
                    EdgeKind::Resource,
                ));
            }
        }
        removed
    }
}
