impl IndexedWorkspaceMap {
    /// Jest's effective custom export conditions already include the test
    /// environment defaults. `import`/`require` and `default` stay built in.
    pub fn jest_resolver(&self, names: &[String], unknown: bool) -> Option<VitestResolver> {
        let project_node_keys = unknown || !names.iter().any(|name| name == "node");
        if self.vitest_keys(project_node_keys).is_empty() {
            return None;
        }
        Some(VitestResolver {
            workspace: self.clone(),
            conditions: names.to_vec(),
            unknown,
            project_node_keys,
            profile: RunnerConditionProfile::Jest,
        })
    }
}
