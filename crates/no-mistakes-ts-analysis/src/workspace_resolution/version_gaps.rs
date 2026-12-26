/// Possible visible declaration paths from a classified type operation. Only
/// recall-oriented test plans may link these to the importing file.
#[derive(Clone, Debug)]
pub struct VersionGap {
    pub reader: PathBuf,
    pub specifier: String,
    pub candidates: Vec<PathBuf>,
}

impl IndexedWorkspaceMap {
    pub(crate) fn classify_workspace_load(
        &self,
        specifier: &str,
        importer: &Path,
        visible: &dyn VisiblePathLookup,
        load: WorkspaceLoadKind,
        conditions: &[String],
        shadowed: impl FnOnce() -> bool,
    ) -> Option<PathBuf> {
        if load == WorkspaceLoadKind::Type && self.has_type_versions() {
            if shadowed() {
                return None;
            }
            if let Some(paths) = self.versioned_type_load(specifier, importer, visible) {
                if !paths.possible.is_empty() {
                    self.record_version_gap(specifier, importer, visible, paths.possible);
                }
                return paths.certain.and_then(|path| visible.visible_alias(&path));
            }
        }
        self.resolve_with_conditions(specifier, importer, visible, load, conditions)
    }

    fn record_version_gap(
        &self,
        specifier: &str,
        reader: &Path,
        visible: &dyn VisiblePathLookup,
        paths: Vec<PathBuf>,
    ) {
        let candidates: Vec<_> = paths
            .into_iter()
            .filter_map(|path| visible.visible_alias(&path))
            .collect();
        if candidates.is_empty() {
            return;
        }
        self.type_versions
            .gaps
            .lock()
            .expect("typesVersions readers")
            .entry(reader.to_path_buf())
            .or_default()
            .insert(specifier.to_owned(), candidates);
    }

    pub fn version_candidates(&self, reader: &Path, specifier: &str) -> Vec<PathBuf> {
        if !self.has_type_versions() {
            return Vec::new();
        }
        self.type_versions
            .gaps
            .lock()
            .expect("typesVersions readers")
            .get(reader)
            .and_then(|imports| imports.get(specifier))
            .cloned()
            .unwrap_or_default()
    }

    pub fn version_gaps(&self) -> Vec<VersionGap> {
        if !self.has_type_versions() {
            return Vec::new();
        }
        let mut gaps = Vec::new();
        let readers = self
            .type_versions
            .gaps
            .lock()
            .expect("typesVersions readers");
        for (reader, imports) in readers.iter() {
            for (specifier, candidates) in imports {
                gaps.push(VersionGap {
                    reader: reader.clone(),
                    specifier: specifier.clone(),
                    candidates: candidates.clone(),
                });
            }
        }
        gaps
    }
}
