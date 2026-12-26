use super::{FxHashSet, Module, Modules, Path};

impl<'a> Modules<'a> {
    // Only after duplicate attachments have been merged can a file be
    // classified as having a unique parent. Cache failed walks as well.
    pub(super) fn index_crate_roots(&mut self) {
        for file in self.files {
            let root = self.find_root(file);
            self.crate_roots.insert(file, root);
        }
    }

    pub(in super::super) fn crate_root(&self, file: &'a Path) -> Option<Module<'a>> {
        self.crate_roots
            .get(file)
            .copied()
            .unwrap_or_else(|| self.find_root(file))
            .map(Module::root)
    }

    fn find_root(&self, mut file: &'a Path) -> Option<&'a Path> {
        let mut visited = FxHashSet::default();
        while visited.insert(file) {
            if let Some(root) = self.crate_roots.get(file) {
                return *root;
            }
            let Some(parents) = self.parents.get(file) else {
                return self.roots.contains(file).then_some(file);
            };
            let [parent] = parents.as_slice() else {
                return None;
            };
            file = parent.module.file;
        }
        None
    }
}
