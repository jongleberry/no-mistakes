use super::{BTreeMap, BTreeSet, CollectedLangFacts, CorrespondenceFacts, Path, PathBuf};

impl CollectedLangFacts {
    pub(crate) fn kotlin_callers(&self, path: &Path) -> Option<&BTreeSet<PathBuf>> {
        let facts = self.correspondence.get()?;
        facts
            .possible
            .get_or_init(|| facts.possible_users())
            .get(path)
    }
}

impl CorrespondenceFacts {
    // Resolve only against declared extensions. A possible receiver match does
    // not establish a dependency, even when the declaration is unique.
    fn possible_users(&self) -> BTreeMap<PathBuf, BTreeSet<PathBuf>> {
        let mut extensions = BTreeMap::new();
        for (path, file) in &self.kotlin {
            for (scope, label) in &file.extensions {
                extensions
                    .entry((scope.as_str(), label.as_str()))
                    .or_insert_with(Vec::new)
                    .push(path);
            }
        }
        let mut result = BTreeMap::new();
        for (path, file) in &self.kotlin {
            let namespace = file.namespace.as_str();
            // A same-name member does not prove the receiver type or overload.
            for label in &file.accesses {
                let imports = file
                    .imports
                    .get(label)
                    .map(|(ns, n)| (ns.as_str(), n.as_str()));
                let stars = file
                    .star_imports
                    .iter()
                    .map(|ns| (ns.as_str(), label.as_str()));
                for key in imports
                    .into_iter()
                    .chain(stars)
                    .chain([(namespace, label.as_str())])
                {
                    for &target in extensions.get(&key).into_iter().flatten() {
                        if target == path {
                            continue;
                        }
                        // Configured source roots can share a Kotlin package.
                        result
                            .entry(target.clone())
                            .or_insert_with(BTreeSet::new)
                            .insert(path.clone());
                    }
                }
            }
        }
        result
    }
}
