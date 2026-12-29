use super::{
    push_file_edges, Edge, EdgeKind, LangFactMap, LinkedInputs, Path, PathBuf, PathInterner,
    RepoPath,
};

pub(super) fn emit(
    links: &LinkedInputs,
    facts: &LangFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    for file in facts.files.values() {
        let Some(package) = &file.package else {
            continue;
        };
        let mut emit = |_: &str, target: &PathBuf| {
            push_file_edges(
                edges,
                &file.path,
                [target],
                EdgeKind::PythonImport,
                interner,
            );
        };
        for target in facts
            .unresolved_modules
            .get(&file.path)
            .into_iter()
            .flatten()
        {
            links.probe_python(facts, package, target, true, &mut emit);
        }
        for name in &file.imports {
            links.probe_python(facts, package, name, false, &mut emit);
        }
    }
}

impl LinkedInputs {
    fn python_files(&self, facts: &LangFactMap, path: &Path) -> Vec<PathBuf> {
        self.project_targets(path)
            .into_iter()
            .filter(|target| facts.files.contains_key(target))
            .collect()
    }

    // A patch may name attributes below its module. Check the same candidates
    // as the edge pass before diagnosing a missing child of a real package.
    pub(crate) fn python_prefix(
        &self,
        facts: &LangFactMap,
        package: &str,
        name: &str,
    ) -> Option<(String, PathBuf)> {
        let mut best: Option<(String, PathBuf)> = None;
        self.probe_python(facts, package, name, true, &mut |prefix, target| {
            if best
                .as_ref()
                .is_none_or(|(current, _)| prefix.len() > current.len())
            {
                best = Some((prefix.to_owned(), target.clone()));
            }
        });
        best
    }

    fn probe_python(
        &self,
        facts: &LangFactMap,
        package: &str,
        name: &str,
        string_target: bool,
        emit: &mut impl FnMut(&str, &PathBuf),
    ) {
        let module = name.replace('.', "/");
        for root in facts.import_roots.get(package).into_iter().flatten() {
            let mut prefix = Some(name);
            let mut linked_child = false;
            while let Some(part) = prefix {
                let base = RepoPath::resolve_os_path(root, &module[..part.len()]);
                // Walk lexical parents, including ordinary packages above the link.
                let init = base.join("__init__.py");
                let init_targets = self.python_files(facts, &init);
                if !init_targets.is_empty() {
                    for target in &init_targets {
                        emit(part, target);
                    }
                    linked_child = true;
                } else if facts.files.contains_key(&init) {
                    // An ordinary initializer shadows even a linked sibling module.
                    if linked_child {
                        emit(part, &init);
                    }
                } else if string_target || part == name {
                    let mod_targets = self.python_files(facts, &base.with_extension("py"));
                    if !mod_targets.is_empty() {
                        for target in &mod_targets {
                            emit(part, target);
                        }
                        linked_child = true;
                    }
                }
                prefix = part.rsplit_once('.').map(|(parent, _)| parent);
            }
        }
    }
}
