impl<'a> Modules<'a> {
    pub(super) fn test_module(&self, file: &'a Path, parsed: &Parsed) -> bool {
        if parsed.test_only {
            return true;
        }
        if self.roots.contains(file) {
            return false;
        }
        if !self.parents.contains_key(file) {
            return parsed.has_test_functions;
        }
        let mut pending = vec![file];
        let mut visited = crate::fx::FxHashSet::default();
        let mut found_test = false;
        while let Some(file) = pending.pop() {
            if !visited.insert(file) {
                continue;
            }
            if self
                .inventory
                .get(file)
                .is_some_and(|(_, parsed)| parsed.test_only)
            {
                found_test = true;
                continue;
            }
            if self.roots.contains(file) {
                return false;
            }
            let Some(parents) = self.parents.get(file) else {
                // An include! fragment can leave a declaration without an indexed parent.
                if !parsed.has_test_functions {
                    return false;
                }
                continue;
            };
            for parent in parents {
                if parent.test_only {
                    found_test = true;
                } else {
                    pending.push(parent.module.file);
                }
            }
        }
        found_test || parsed.has_test_functions
    }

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
                pending.extend(parents.iter().map(|parent| parent.module.file));
            } else if !self.roots.contains(file) {
                return false;
            }
        }
        found_test
    }
}
