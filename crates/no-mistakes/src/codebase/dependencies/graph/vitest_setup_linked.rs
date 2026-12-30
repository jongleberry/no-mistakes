impl DepGraph {
    fn append_linked_discovery_edges(&self, edges: &mut Vec<CanonicalEdge<NodeId, EdgeKind>>) {
        for project in &self.vitest_setup_projects {
            for (test, (_, links)) in &project.linked_tests {
                for link in links {
                    edges.push(CanonicalEdge::new(
                        NodeId::file(test),
                        NodeId::file(link),
                        EdgeKind::Resource,
                    ));
                }
            }
        }
    }
}
