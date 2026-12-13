/// Reuse one prepared view for a configured Git boundary, rather than
/// rediscovering the same index for each sibling project. Never ascend into a
/// shared outer ancestor: an unrelated enclosing repository is not an opt-in
/// extension of the configured scope.
fn snapshot_scope_root(request_root: &Path, root: &Path) -> PathBuf {
    let boundary = root
        .ancestors()
        .take_while(|ancestor| !request_root.starts_with(ancestor))
        .find(|ancestor| ancestor.join(".git").exists());
    boundary.map_or_else(
        || {
            if root.starts_with(request_root) {
                request_root.to_path_buf()
            } else {
                root.to_path_buf()
            }
        },
        Path::to_path_buf,
    )
}

impl VisiblePathSnapshot {
    /// A parent Git index lists a nested checkout as one entry. Project its
    /// own cached inventory only for the configured subtree.
    pub(crate) fn extend_nested_project_files(&self, project: &Path, files: &mut Vec<PathBuf>) {
        if !self.has_complete_request_inventory()
            || !project.starts_with(&self.request_root)
            || project == self.request_root
            || self.cached_scope_root(project) == self.request_root
        {
            return;
        }
        let classifier = self.classifier_for(project);
        files.extend(
            self.paths_for(project)
                .iter()
                .filter(|path| {
                    classifier
                        .classification_for(path)
                        .is_some_and(|kind| kind.target_is_file())
                })
                .cloned(),
        );
    }

    /// An exact include can cross a Git boundary without admitting siblings
    /// to the parent repository's glob or graph inventory.
    pub(crate) fn nested_file_visible(&self, path: &Path) -> bool {
        let Some(dir) = path
            .parent()
            .filter(|dir| dir.starts_with(&self.request_root))
        else {
            return false;
        };
        // Verify enclosing inventories from the outside in. An ignored local
        // checkout cannot supply tests to a clean checkout of the parent.
        let mut boundaries = Vec::new();
        let mut boundary = self.cached_scope_root(dir);
        while boundary != self.request_root {
            let parent = boundary.parent().expect("nested scope has a parent");
            let enclosing = self.cached_scope_root(parent);
            boundaries.push(boundary);
            boundary = enclosing;
        }
        let mut owner = &self.request_root;
        for child in boundaries.iter().rev() {
            let classifier = self.classifier_for(owner);
            // Git lists untracked checkout directories with a trailing slash.
            if classifier.classification_for(child).is_none()
                && classifier.classification_for(&child.join("")).is_none()
            {
                return false;
            }
            owner = child;
        }
        !boundaries.is_empty()
            && self
                .classification_for(owner, path)
                .is_some_and(|kind| kind.target_is_file())
    }

    fn cached_scope_root(&self, root: &Path) -> PathBuf {
        let mut scopes = self
            .scope_roots
            .lock()
            .expect("snapshot scope mutex poisoned");
        scopes
            .entry(root.to_path_buf())
            .or_insert_with(|| snapshot_scope_root(&self.request_root, root))
            .clone()
    }
}
