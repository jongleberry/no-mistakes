/// Possible visible declaration paths from a classified import. Only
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
        (load, mode): (WorkspaceLoadKind, TypeScriptResolutionMode),
        conditions: &[String],
        shadowed: impl FnOnce() -> bool,
    ) -> Option<PathBuf> {
        if load.loads_types(conditions) && self.has_type_versions() {
            if shadowed() {
                return None;
            }
            if let Some(paths) = self.versioned_type_load(specifier, importer, visible, load, mode, conditions)
            {
                if !paths.possible.is_empty() {
                    self.record_version_gap(specifier, importer, visible, paths.possible);
                }
                return paths.certain.and_then(|path| visible.visible_alias(&path));
            }
        }
        self.resolve_with_conditions(specifier, importer, visible, load, conditions)
            .or_else(|| {
                let package = self.package_by_name(specifier)?;
                let manifest = self.typescript_entries.get(&package.dir)?;
                visible.visible_alias(manifest.unbuilt_entry.as_deref()?)
            })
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
        let mut gaps = self.type_versions.gaps.lock().expect("typesVersions readers");
        // One reader can both import and require the same specifier.
        let merged = gaps
            .entry(reader.to_path_buf())
            .or_default()
            .entry(specifier.to_owned())
            .or_default();
        merged.extend(candidates);
        merged.sort_unstable();
        merged.dedup();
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

fn has_typescript_extension(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|s| s.to_str()),
        Some("js" | "jsx" | "cjs" | "mjs" | "ts" | "tsx" | "cts" | "mts" | "json")
    )
}

include!("version_probe.rs");

impl TypeVersions {
    pub fn add_consumer_chains<'a>(
        &mut self,
        root: &Path,
        directories: impl Iterator<Item = &'a Path>,
        sources: &dyn crate::source_access::SourceAccess,
    ) {
        if self.packages.is_empty() && self.conditions.is_empty() {
            return;
        }
        // A visited directory already accounts for every ancestor up to root,
        // including missing installs. Sibling readers stop at the first join.
        let mut seen = std::collections::HashSet::new();
        for directory in directories {
            for dir in directory.ancestors() {
                if !dir.starts_with(root) || !seen.insert(dir) {
                    break;
                }
                self.add_consumer(dir, sources);
            }
        }
    }
}
