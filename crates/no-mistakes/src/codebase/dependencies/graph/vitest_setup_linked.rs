impl DepGraph {
    fn append_linked_discovery_edges(&self, edges: &mut Vec<CanonicalEdge<NodeId, EdgeKind>>) {
        for project in &self.vitest_setup_projects {
            let kind = if project.runner == crate::codebase::test_discovery::TestRunner::Playwright {
                EdgeKind::Resource
            } else {
                EdgeKind::VitestSetup(VitestSetupField::SetupFiles)
            };
            for (test, (_, links)) in &project.linked_tests {
                for link in links {
                    edges.push(CanonicalEdge::new(NodeId::file(test), NodeId::file(link), kind));
                }
            }
        }
    }
}
