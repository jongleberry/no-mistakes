#[derive(Clone, Default)]
struct LinkedMatcher {
    files: BTreeMap<PathBuf, Vec<PathBuf>>,
    included: BTreeMap<PathBuf, Vec<PathBuf>>,
}

impl LinkedMatcher {
    fn is_empty(&self) -> bool {
        self.files.is_empty() && self.included.is_empty()
    }

    fn matches(&self, file: &Path) -> bool {
        self.files.contains_key(file) || self.included.contains_key(file)
    }

    fn push_links_for(&self, file: &Path, out: &mut Vec<PathBuf>) {
        if let Some(links) = self.files.get(file) {
            out.extend(links.iter().cloned());
        }
        if let Some(links) = self.included.get(file) {
            out.extend(links.iter().cloned());
        }
    }
}

impl CatalogBuilder<'_> {
    fn record_linked_extends(&self, base: &Path, effective: &mut EffectiveConfig) {
        let Some(sources) = self.sources.filter(|s| s.has_directory_links()) else {
            return;
        };
        let (targets, followed) = sources.project_linked_walk(base);
        effective.linked_dirs.extend(followed);
        effective.identity.extend(targets);
    }

    fn record_linked_references(
        &self,
        references: &[PathBuf],
        ref_links: &mut BTreeMap<PathBuf, Vec<PathBuf>>,
    ) {
        let Some(sources) = self.sources.filter(|s| s.has_directory_links()) else {
            return;
        };
        for reference in references {
            let (_, followed) = sources.project_linked_walk(reference);
            if !followed.is_empty() {
                ref_links
                    .entry(normalize_path(reference))
                    .or_default()
                    .extend(followed);
            }
        }
    }

    fn populate_linked_matcher(&self, matcher: &mut ConfigMatcher) {
        let Some(sources) = self.sources.filter(|s| s.has_directory_links()) else {
            return;
        };
        let mut linked = LinkedMatcher::default();
        if let Some(files) = &matcher.files {
            for entry in files {
                let (targets, followed) = sources.project_linked_walk(entry);
                if followed.is_empty() {
                    continue;
                }
                for target in targets {
                    let slot = linked.files.entry(normalize_path(&target)).or_default();
                    slot.extend(followed.iter().cloned());
                    slot.sort();
                    slot.dedup();
                }
            }
        }
        if matcher.includes.is_some() {
            for path in self.visible_paths {
                let file = normalize_path(path);
                if matcher.owns_source(&file) {
                    continue;
                }
                for alias in sources.linked_directory_aliases(&file) {
                    let alias = normalize_path(&alias);
                    if matcher.owns(&alias) {
                        let (_, followed) = sources.project_linked_walk(&alias);
                        if !followed.is_empty() {
                            let slot = linked.included.entry(file.clone()).or_default();
                            slot.extend(followed);
                            slot.sort();
                            slot.dedup();
                        }
                    }
                }
            }
        }
        if !linked.is_empty() {
            matcher.linked = Some(Box::new(linked));
        }
    }
}

impl TsConfigCatalog {
    pub fn has_linked_configs(&self) -> bool {
        self.has_linked_configs
    }

    /// Directory links traversed to load or match `file`'s owning tsconfig
    /// (`extends`, `references`, `files`, or `include`).
    pub fn linked_dirs_for(&self, file: &Path) -> Vec<PathBuf> {
        if !self.has_linked_configs {
            return Vec::new();
        }
        let file = normalize_path(file);
        let Some(index) = self.silent_selection(&file) else {
            return Vec::new();
        };
        let config = &self.configs[index];
        let mut out = config.linked_dirs.clone();
        if let Some(linked) = &config.matcher.linked {
            linked.push_links_for(&file, &mut out);
        }
        out.sort();
        out.dedup();
        out
    }
}
