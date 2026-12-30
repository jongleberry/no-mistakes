use super::{
    push_file_edges, Edge, EdgeKind, LangFactMap, LinkedInputs, Path, PathBuf, PathInterner,
    RepoPath,
};

pub(super) fn emit(
    links: &LinkedInputs,
    facts: &LangFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
    track_links: bool,
) {
    for file in facts.files.values() {
        let Some(package) = &file.package else {
            continue;
        };
        let mut emit = |prefix: Option<&str>, target: &PathBuf| {
            if prefix.is_none() && !track_links {
                return;
            }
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
            let Some(prefix) = prefix else { return };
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
        emit: &mut impl FnMut(Option<&str>, &PathBuf),
    ) {
        let own_roots = facts.import_roots.get(package);
        if self.probe_python_roots(facts, own_roots, name, string_target, true, emit) {
            return;
        }
        // Python stops at the first package owning the top-level name.
        let top = name.split('.').next().unwrap_or_default();
        if self.owns_python_top(facts, own_roots, top) {
            return;
        }
        for (other, roots) in &facts.import_roots {
            if other != package {
                self.probe_python_roots(facts, Some(roots), name, string_target, false, emit);
            }
        }
    }

    fn owns_python_top(
        &self,
        facts: &LangFactMap,
        roots: Option<&std::collections::BTreeSet<PathBuf>>,
        top: &str,
    ) -> bool {
        let top_path = top.replace('.', "/");
        roots.into_iter().flatten().any(|root| {
            let base = RepoPath::resolve_os_path(root, &top_path);
            let init = base.join("__init__.py");
            let module = base.with_extension("py");
            facts.files.contains_key(&init)
                || facts.files.contains_key(&module)
                || !self.python_files(facts, &init).is_empty()
                || !self.python_files(facts, &module).is_empty()
        })
    }

    fn probe_python_roots(
        &self,
        facts: &LangFactMap,
        roots: Option<&std::collections::BTreeSet<PathBuf>>,
        name: &str,
        string_target: bool,
        allow_top_level_module: bool,
        emit: &mut impl FnMut(Option<&str>, &PathBuf),
    ) -> bool {
        let module = name.replace('.', "/");
        let mut matched = false;
        for root in roots.into_iter().flatten() {
            let mut prefix = Some(name);
            let mut linked_child = false;
            while let Some(part) = prefix {
                let base = RepoPath::resolve_os_path(root, &module[..part.len()]);
                // Walk lexical parents, including ordinary packages above the link.
                let init = base.join("__init__.py");
                // Link edges do not establish module ownership or a patch prefix.
                let (init_targets, dirs) = self.matched_projection(&init, |p| facts.files.contains_key(p));
                for dir in &dirs {
                    emit(None, dir);
                }
                if !init_targets.is_empty() {
                    for target in &init_targets {
                        emit(Some(part), target);
                        matched = true;
                    }
                    linked_child = true;
                } else if facts.files.contains_key(&init) {
                    // An ordinary initializer shadows even a linked sibling module.
                    if linked_child {
                        emit(Some(part), &init);
                        matched = true;
                    }
                } else if (string_target || part == name)
                    && (allow_top_level_module || part.contains('.'))
                {
                    let (mod_targets, dirs) = self.matched_projection(&base.with_extension("py"), |p| facts.files.contains_key(p));
                    for dir in &dirs {
                        emit(None, dir);
                    }
                    if !mod_targets.is_empty() {
                        for target in &mod_targets {
                            emit(Some(part), target);
                            matched = true;
                        }
                        linked_child = true;
                    }
                }
                prefix = part.rsplit_once('.').map(|(parent, _)| parent);
            }
        }
        matched
    }
}
