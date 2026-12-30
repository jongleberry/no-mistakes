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
    fn resource(&self, key: &ResourceResolutionKey) -> Option<ResourceResolutionKey> {
        use ResourceResolutionKey as Key;
        match key {
            Key::Directory(path) => self.project(path).map(Key::Directory),
            Key::Glob { cwd, pattern } => {
                let prefix = literal_directory(pattern);
                let dir = crate::codebase::ts_resolver::normalize_path(&cwd.join(prefix));
                Some(Key::Glob {
                    cwd: self.project(&dir)?,
                    pattern: pattern[prefix.len()..].to_string(),
                })
            }
            _ => None,
        }
    }

    fn expand_resource(
        &self,
        key: &ResourceResolutionKey,
        candidates: &[PathBuf],
        session: &crate::codebase::analysis_session::AnalysisSession,
    ) -> Option<Vec<PathBuf>> {
        use ResourceResolutionKey as Key;
        let targets_or = |path: &Path| {
            let found = self.descendant_targets(path);
            if found.is_empty() {
                vec![path.to_path_buf()]
            } else {
                found
            }
        };
        let sort_dedup = |mut out: Vec<PathBuf>| {
            out.sort();
            out.dedup();
            out
        };
        let linked = match key {
            Key::Glob { .. } if self.directory_links.is_empty() => {
                return expand_resource_key(key, candidates);
            }
            Key::Glob { .. } | Key::Directory(_) => self.resource(key),
            _ => None,
        };
        match key {
            Key::Exact(path) => {
                let out: Vec<_> = targets_or(path)
                    .iter()
                    .flat_map(|p| exact_candidate(p, candidates))
                    .cloned()
                    .collect();
                Some(sort_dedup(out))
            }
            Key::FirstExisting(paths) => {
                let out = paths.iter().find_map(|place| {
                    let found: Vec<_> = targets_or(place)
                        .iter()
                        .flat_map(|p| exact_candidate(p, candidates))
                        .cloned()
                        .collect();
                    (!found.is_empty()).then(|| sort_dedup(found))
                });
                Some(out.unwrap_or_default())
            }
            Key::Emitted(paths) => {
                let out = paths.iter().find_map(|place| {
                    let found: Vec<_> = targets_or(place)
                        .iter()
                        .flat_map(|p| emitted_targets(p, candidates))
                        .collect();
                    (!found.is_empty()).then(|| sort_dedup(found))
                });
                Some(out.unwrap_or_default())
            }
            Key::HtmlBundle(page) => {
                let (mut out, mut ok) = (Vec::new(), false);
                for p in targets_or(page) {
                    if let Some(path) = exact_candidate(&p, candidates).first() {
                        if let Some(mut scripts) = html_scripts::targets(path, candidates, session)
                        {
                            ok = true;
                            out.append(&mut scripts);
                        }
                    }
                }
                ok.then(|| sort_dedup(out))
            }
            Key::Glob { .. } | Key::Directory(_) => match linked.as_ref().unwrap_or(key) {
                Key::Glob { cwd, pattern } => glob_targets(candidates, cwd, pattern, Some(self)),
                probe => expand_resource_key(probe, candidates),
            },
        }
    }
}
