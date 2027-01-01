pub(crate) struct ImportPass {
    pub(crate) edges: Vec<Edge>,
    pub(crate) edge_roles: EdgeRoles,
    pub(crate) targets: ImportTargetMap,
}

impl Default for ImportPass {
    fn default() -> Self {
        Self {
            edges: Vec::new(),
            edge_roles: fx_map(),
            targets: fx_map(),
        }
    }
}

impl std::ops::Deref for ImportPass {
    type Target = Vec<Edge>;

    fn deref(&self) -> &Self::Target {
        &self.edges
    }
}
