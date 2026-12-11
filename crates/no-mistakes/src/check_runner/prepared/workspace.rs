pub struct SharedWorkspace {
    pub map: Option<Arc<no_mistakes::codebase::workspaces::IndexedWorkspaceMap>>,
    pub deadlines: bool,
    pub test_body_selection: Option<Arc<no_mistakes::codebase::rules::test_no_duplicate_bodies::TestBodySelection>>,
}
