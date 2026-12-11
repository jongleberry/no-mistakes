pub struct SharedWorkspace {
    pub map: Option<Arc<no_mistakes::codebase::workspaces::IndexedWorkspaceMap>>,
    pub deadlines: bool,
    pub test_body_paths: Option<Arc<std::collections::BTreeSet<std::path::PathBuf>>>,
}
