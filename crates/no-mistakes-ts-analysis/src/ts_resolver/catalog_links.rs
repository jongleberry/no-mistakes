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
        if let Some(includes) = &matcher.includes {
            let aliases = sources.linked_visible_aliases();
            if !aliases.is_empty() {
                for entry in aliases {
                    if entry.followed.is_empty()
                        || !includes
                            .iter()
                            .any(|rule| rule.absolute || entry.alias.starts_with(&rule.base))
                        || !self.visible.contains(&entry.target)
                        || matcher.owns_source(&entry.target)
                    {
                        continue;
                    }
                    if matcher.owns(&entry.alias) {
                        let slot = linked.included.entry(entry.target.clone()).or_default();
                        slot.extend(entry.followed.iter().cloned());
                        slot.sort();
                        slot.dedup();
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
