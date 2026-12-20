/// Retain the immutable catalog owner so invocation-local addresses cannot be
/// recycled while supplemental resolver projections still refer to them.
#[derive(Debug, Clone)]
pub struct WorkspaceProjectionKey(std::sync::Arc<WorkspaceMap>);

impl PartialEq for WorkspaceProjectionKey {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for WorkspaceProjectionKey {}
impl std::hash::Hash for WorkspaceProjectionKey {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&(std::sync::Arc::as_ptr(&self.0) as usize), state);
    }
}
impl IndexedWorkspaceMap {
    pub fn projection_key(&self) -> WorkspaceProjectionKey {
        WorkspaceProjectionKey(std::sync::Arc::clone(&self.workspace))
    }
}

impl IndexedWorkspaceMap {
    /// The ordinary symbol index historically ignores array and Node-only
    /// branches. Share names and directories, but keep resolution cache keys
    /// distinct when that projection differs from the runtime catalog.
    pub fn with_reverse_packages(mut self, overrides: Vec<(usize, WorkspacePackage)>) -> Self {
        if !overrides.is_empty() {
            let mut reverse = self.workspace.as_ref().clone();
            for (index, package) in overrides {
                reverse.packages[index] = package;
            }
            self.reverse_workspace = Some(std::sync::Arc::new(reverse));
        }
        self
    }

    pub fn with_reverse_root_package(mut self, root_package: Option<WorkspacePackage>) -> Self {
        if let Some(root_package) = root_package {
            let mut reverse = self
                .reverse_workspace
                .as_deref()
                .unwrap_or(self.workspace.as_ref())
                .clone();
            reverse.root_package = Some(root_package);
            self.reverse_workspace = Some(std::sync::Arc::new(reverse));
        }
        self
    }

    pub fn for_reverse_queries(self: &std::sync::Arc<Self>) -> std::sync::Arc<Self> {
        match &self.reverse_workspace {
            None => std::sync::Arc::clone(self),
            Some(workspace) => std::sync::Arc::new(Self {
                workspace: std::sync::Arc::clone(workspace),
                ..self.as_ref().clone()
            }),
        }
    }
}
