impl<'a> Modules<'a> {
    pub(super) fn only_test_roots(&self, file: &'a Path, tests: &PathSet) -> bool {
        let mut pending = vec![file];
        let mut visited = std::collections::HashSet::new();
        let mut found_test = false;
        while let Some(file) = pending.pop() {
            if !visited.insert(file) {
                continue;
            }
            if self.roots.contains(file) {
                if !tests.contains(file) {
                    return false;
                }
                found_test = true;
            }
            if let Some(parents) = self.parents.get(file) {
                pending.extend(parents.iter().map(|parent| parent.file));
            } else if !self.roots.contains(file) {
                return false;
            }
        }
        found_test
    }
}
