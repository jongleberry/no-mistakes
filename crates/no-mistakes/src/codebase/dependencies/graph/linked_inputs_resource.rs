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

    fn resource_targets_or(&self, path: &Path) -> Vec<PathBuf> {
        Self::file_candidates(path.to_path_buf(), Some(self))
    }

    fn expand_first_match(
        &self,
        paths: &[PathBuf],
        mut resolve: impl FnMut(&Path) -> Vec<PathBuf>,
    ) -> Option<Vec<PathBuf>> {
        let out = paths.iter().find_map(|place| {
            let mut found: Vec<_> = self
                .resource_targets_or(place)
                .iter()
                .flat_map(|p| resolve(p))
                .collect();
            if found.is_empty() {
                None
            } else {
                found.sort();
                found.dedup();
                Some(found)
            }
        });
        Some(out.unwrap_or_default())
    }

    fn expand_html_bundle(
        &self,
        page: &Path,
        candidates: &[PathBuf],
        session: &crate::codebase::analysis_session::AnalysisSession,
    ) -> Option<Vec<PathBuf>> {
        let (mut out, mut ok) = (Vec::new(), false);
        for p in self.resource_targets_or(page) {
            if let Some(path) = exact_candidate(&p, candidates).first() {
                if let Some(mut scripts) = html_scripts::targets(path, candidates, session) {
                    ok = true;
                    out.append(&mut scripts);
                }
            }
        }
        if ok {
            out.sort();
            out.dedup();
            Some(out)
        } else {
            None
        }
    }

    fn expand_resource(
        &self,
        key: &ResourceResolutionKey,
        candidates: &[PathBuf],
        session: &crate::codebase::analysis_session::AnalysisSession,
    ) -> Option<Vec<PathBuf>> {
        use ResourceResolutionKey as Key;
        let mut followed = Vec::new();
        let linked = match key {
            Key::Glob { .. } if self.directory_links.is_empty() => {
                return expand_resource_key(key, candidates);
            }
            Key::Glob { .. } | Key::Directory(_) => self.resource(key, &mut followed),
            _ => None,
        };
        match key {
            Key::Exact(path) => {
                let mut out: Vec<_> = self
                    .resource_targets_or(path)
                    .iter()
                    .flat_map(|p| exact_candidate(p, candidates))
                    .cloned()
                    .collect();
                out.sort();
                out.dedup();
                Some(out)
            }
            Key::FirstExisting(paths) => {
                self.expand_first_match(paths, |p| exact_candidate(p, candidates).to_vec())
            }
            Key::Emitted(paths) => self.expand_first_match(paths, |p| emitted_targets(p, candidates)),
            Key::HtmlBundle(page) => self.expand_html_bundle(page, candidates, session),
            Key::Glob { .. } | Key::Directory(_) => {
                let mut targets = match linked.as_ref().unwrap_or(key) {
                    Key::Glob { cwd, pattern } => glob_targets(candidates, cwd, pattern, Some(self)),
                    probe => expand_resource_key(probe, candidates),
                }?;
                if !followed.is_empty() && !targets.is_empty() {
                    targets.extend(followed);
                    targets.sort();
                    targets.dedup();
                }
                Some(targets)
            }
        }
    }
}
