impl LinkedInputs {
    // Both Terraform module calls and output references use the projected
    // directory as the key into the configured module inventory.
    fn project_module_sources(&self, facts: &mut TerraformFactMap) {
        let blocks = facts.files.values_mut().flat_map(|file| &mut file.blocks);
        let dirs = blocks.filter_map(|block| block.module_source_dir.as_mut());
        for path in dirs.chain(facts.module_sources.values_mut()) {
            if let Some(target) = self.project(path) {
                *path = target;
            }
        }
    }

    // Keep the original call site and key for diagnostics. Only the lookup
    // changes, and expansion still runs against the safe candidate list.
    fn resource(
        &self,
        key: &ResourceResolutionKey,
        followed: &mut Vec<PathBuf>,
    ) -> Option<ResourceResolutionKey> {
        use ResourceResolutionKey as Key;
        let mut project = |path: &Path| {
            self.project_walk(path, false, |link| followed.push(link.to_owned())).pop()
        };
        match key {
            Key::Directory(path) => project(path).map(Key::Directory),
            Key::Glob { cwd, pattern } => {
                let prefix = literal_directory(pattern);
                let dir = crate::codebase::ts_resolver::normalize_path(&cwd.join(prefix));
                Some(Key::Glob {
                    cwd: project(&dir)?,
                    pattern: pattern[prefix.len()..].to_string(),
                })
            }
            _ => None,
        }
    }

    // A failed probe still depends on every directory link it crossed. Keep
    // those separate until first-match precedence and diagnostics are settled.
    fn expand_resource(
        &self,
        key: &ResourceResolutionKey,
        candidates: &[PathBuf],
        session: &crate::codebase::analysis_session::AnalysisSession,
    ) -> ResourceExpansion {
        use ResourceResolutionKey as Key;
        let mut followed = Vec::new();
        let mut places = |path: &Path| {
            Self::file_candidates(path.to_owned(), Some(self), |link| followed.push(link.to_owned()))
        };
        let targets = match key {
            Key::Exact(path) => Some(places(path).iter()
                .flat_map(|p| exact_candidate(p, candidates)).cloned().collect()),
            Key::FirstExisting(paths) | Key::Emitted(paths) => {
                let found = paths.iter().map(|path| {
                    places(path).iter().flat_map(|p| {
                        if matches!(key, Key::Emitted(_)) {
                            emitted_targets(p, candidates)
                        } else {
                            exact_candidate(p, candidates).to_vec()
                        }
                    }).collect::<Vec<_>>()
                }).find(|found| !found.is_empty());
                Some(found.unwrap_or_default())
            }
            Key::HtmlBundle(page) => {
                let mut scripts = None;
                for path in places(page) {
                    if let Some(targets) = exact_candidate(&path, candidates).first()
                        .and_then(|p| html_scripts::targets(p, candidates, session))
                    {
                        scripts.get_or_insert_with(Vec::new).extend(targets);
                    }
                }
                scripts
            }
            Key::Glob { .. } | Key::Directory(_) => {
                let linked = self.resource(key, &mut followed);
                match linked.as_ref().unwrap_or(key) {
                    Key::Glob { cwd, pattern } => glob_targets(candidates, cwd, pattern, Some(self)),
                    probe => expand_resource_key(probe, candidates),
                }
            }
        };
        let mut expansion = ResourceExpansion::from(targets);
        expansion.targets.extend(followed);
        expansion.targets.sort();
        expansion.targets.dedup();
        expansion
    }
}

#[derive(Debug, PartialEq, Eq)]
struct ResourceExpansion {
    targets: Vec<PathBuf>,
    unresolved: bool,
}

impl From<Option<Vec<PathBuf>>> for ResourceExpansion {
    fn from(targets: Option<Vec<PathBuf>>) -> Self {
        Self { unresolved: targets.is_none(), targets: targets.unwrap_or_default() }
    }
}
