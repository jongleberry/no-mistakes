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
            if let Some(paths) = self.versioned_type_load(specifier, importer, visible, conditions)
            {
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

fn versioned_default(
    path: &Path,
    package: &WorkspacePackage,
    subpath: Option<&str>,
    resolve: &mut impl FnMut(&Path) -> Option<PathBuf>,
) -> Option<PathBuf> {
    let primary = probe_versioned_target(path, resolve);
    if subpath.is_some() || primary.is_some() || path == package.dir.join("index") {
        return primary;
    }
    probe_versioned_target(&package.dir.join("index"), resolve)
}

fn explicit_js_target(path: &str) -> bool {
    matches!(
        Path::new(path).extension().and_then(|s| s.to_str()),
        Some("js" | "jsx" | "cjs" | "mjs")
    )
}

fn versioned_replacement(
    dir: &Path,
    paths: Vec<(String, bool)>,
    resolve: &mut impl FnMut(&Path) -> Option<PathBuf>,
) -> Option<PathBuf> {
    let mut runtime = None;
    for (path, explicit) in paths {
        let candidate = normalize_path(&dir.join(path));
        if explicit && resolve(&candidate).as_ref() == Some(&candidate) {
            return Some(candidate);
        }
        if let Some(file) = probe_versioned_target(&candidate, resolve) {
            if matches!(
                file.extension().and_then(|s| s.to_str()),
                Some("ts" | "tsx" | "cts" | "mts")
            ) {
                return Some(file);
            }
            runtime.get_or_insert(file);
        }
    }
    runtime
}

// Use the caller's projection for every probe. A JavaScript entry can name
// a declaration even when the emitted implementation is absent.
fn probe_versioned_target(
    path: &Path,
    resolve: &mut impl FnMut(&Path) -> Option<PathBuf>,
) -> Option<PathBuf> {
    let extension = path.extension().and_then(|ext| ext.to_str());
    let suffixes: &[&str] = match extension {
        Some("cjs") => &["cts", "d.cts"],
        Some("mjs") => &["mts", "d.mts"],
        Some("jsx") => &["tsx", "ts", "d.ts"],
        Some("ts" | "tsx" | "cts" | "mts" | "json") => return resolve(path),
        _ => &["ts", "tsx", "d.ts"],
    };
    for suffix in suffixes {
        let candidate = match extension {
            Some("js" | "jsx" | "mjs" | "cjs") => path.with_extension(suffix),
            _ => path.with_added_extension(suffix),
        };
        if let Some(file) = resolve(&candidate) {
            return Some(file);
        }
    }
    if !matches!(extension, Some("js" | "jsx" | "mjs" | "cjs")) {
        for name in ["index.ts", "index.tsx", "index.d.ts"] {
            if let Some(file) = resolve(&path.join(name)) {
                return Some(file);
            }
        }
    }
    resolve(path)
}

impl TypeVersions {
    pub fn add_consumer_chain(
        &mut self,
        root: &Path,
        directory: &Path,
        sources: &dyn crate::source_access::SourceAccess,
        seen: &mut std::collections::HashSet<PathBuf>,
    ) {
        if self.packages.is_empty() {
            return;
        }
        for dir in directory.ancestors() {
            if !dir.starts_with(root) || !seen.insert(dir.to_owned()) {
                break;
            }
            self.add_consumer(dir, sources);
        }
    }
}
