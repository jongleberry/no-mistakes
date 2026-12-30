use super::{BTreeMap, BTreeSet, CollectedLangFacts, CorrespondenceFacts, Path, PathBuf};

impl CollectedLangFacts {
    pub(crate) fn kotlin_callers(&self, path: &Path) -> Option<&BTreeSet<PathBuf>> {
        let facts = self.correspondence.get()?;
        facts
            .possible
            .get_or_init(|| facts.possible_users(self))
            .get(path)
    }
}

impl CorrespondenceFacts {
    // Resolve only against declared extensions. A possible receiver match does
    // not establish a dependency, even when the declaration is unique.
    fn possible_users(&self, facts: &CollectedLangFacts) -> BTreeMap<PathBuf, BTreeSet<PathBuf>> {
        let mut extensions = BTreeMap::new();
        let mut members = BTreeSet::new();
        for (path, file) in &self.kotlin {
            for (scope, label) in &file.extensions {
                extensions
                    .entry((scope.as_str(), label.as_str()))
                    .or_insert_with(Vec::new)
                    .push(path);
            }
            for (class, label, arity) in &file.members {
                members.insert((
                    file.namespace.as_str(),
                    class.as_str(),
                    label.as_str(),
                    arity,
                ));
            }
        }
        let mut result = BTreeMap::new();
        for (path, file) in &self.kotlin {
            let namespace = file.namespace.as_str();
            for (label, receiver, arity) in &file.accesses {
                if let Some(class) = receiver {
                    let (scope, name) = file
                        .imports
                        .get(class)
                        .map_or((namespace, class.as_str()), |(ns, n)| {
                            (ns.as_str(), n.as_str())
                        });
                    if members.contains(&(scope, name, label.as_str(), arity)) {
                        continue;
                    }
                }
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
                        if key.0 == namespace
                            && facts.kotlin.files[path].package.is_some()
                            && facts.kotlin.files[path].package
                                != facts.kotlin.files[target].package
                        {
                            continue;
                        }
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
