impl ImportResolver<'_> {
    fn try_directory(
        &self,
        base: &Path,
        accepts: &mut impl FnMut(&Path, CandidateKind) -> bool,
    ) -> Option<PathBuf> {
        let base = normalize_path(base);
        if let Some(target) = self.try_directory_package_main(&base, accepts) {
            return Some(target);
        }
        Self::try_directory_index(&base, accepts)
    }

    fn try_directory_package_main(
        &self,
        dir: &Path,
        accepts: &mut impl FnMut(&Path, CandidateKind) -> bool,
    ) -> Option<PathBuf> {
        let manifest = dir.join("package.json");
        if !CandidateKind::File.matches(self, &manifest) {
            return None;
        }
        let json = self.read_directory_manifest(&manifest)?;
        let main = directory_package_main(&json)?;
        Self::try_directory_main_target(dir, main, accepts)
    }

    fn read_directory_manifest(&self, manifest: &Path) -> Option<Arc<serde_json::Value>> {
        let json = match &self.sources {
            Some(sources) => sources.parse_json_path(manifest).ok()?,
            // Request-scoped callers supply a SourceStore via ResolverSession or
            // `with_sources`; standalone compatibility callers (such as `resolve_import`)
            // fall through the shared `source_access` gateway. An unreadable or malformed
            // manifest falls back to `<dir>/index.*` to match TypeScript bundler resolution.
            None => {
                // ast-grep-ignore: no-discarded-source-read
                let text = crate::source_access::read_prepared_or_open(None, manifest).ok()?;
                Arc::new(crate::source_access::parse_manifest_json(&text).ok()?)
            }
        };
        Some(json)
    }

    // A paths mapping to a directory uses the manifest's declaration entry
    // even when the runtime entry has not been built.
    fn alias_type_entry(&self, base: &Path) -> Option<PathBuf> {
        let dir = normalize_path(base);
        let manifest = dir.join("package.json");
        if !CandidateKind::File.matches(self, &manifest) {
            return None;
        }
        let json = self.read_directory_manifest(&manifest)?;
        let entry = json.get("typings").or_else(|| json.get("types"))?.as_str()?;
        Self::try_directory_main_target(&dir, entry, &mut |file, _| {
            matches!(explicit_extension(file), Some("ts" | "tsx" | "mts" | "cts"))
                && CandidateKind::File.matches(self, file)
        })
    }

    fn try_directory_main_target(
        dir: &Path,
        main: &str,
        accepts: &mut impl FnMut(&Path, CandidateKind) -> bool,
    ) -> Option<PathBuf> {
        let target = normalize_path(&dir.join(main));
        if matches!(main, "." | "..") || main.ends_with('/') || main.ends_with('\\') {
            return Self::try_directory_index(&target, accepts);
        }
        let file = match explicit_extension(&target) {
            Some(extension) => Self::try_explicit_extension_file(&target, extension, accepts),
            None => Self::try_extensionless_file(&target, accepts),
        };
        file.or_else(|| Self::try_directory_index(&target, accepts))
    }

    fn try_explicit_extension_file(
        base: &Path,
        extension: &str,
        accepts: &mut impl FnMut(&Path, CandidateKind) -> bool,
    ) -> Option<PathBuf> {
        // NodeNext/ESM: for an emitted `.js`/`.mjs`/`.cjs` specifier:
        // 1. TypeScript source (`.ts`/`.tsx`/`.mts`/`.cts`) — highest priority.
        // 2. Literal file — takes precedence over `.jsx` and declarations.
        // 3. `.jsx`/`.d.*` fallbacks — only when the literal file is absent.
        // A `.jsx` specifier takes the literal file first, then `.tsx`, `.ts` and `.d.ts`.
        if let Some(source) =
            Self::try_extensions(base, emitted_source_candidates(extension), accepts)
        {
            return Some(source);
        }
        if accepts(base, CandidateKind::File) {
            return Some(base.to_path_buf());
        }
        Self::try_extensions(base, emitted_fallback_candidates(extension), accepts)
    }

    fn try_extensionless_file(
        base: &Path,
        accepts: &mut impl FnMut(&Path, CandidateKind) -> bool,
    ) -> Option<PathBuf> {
        if accepts(base, CandidateKind::File) {
            return Some(base.to_path_buf());
        }
        for extension in EXTENSIONS {
            let mut candidate = base.as_os_str().to_os_string();
            candidate.push(extension);
            let candidate = PathBuf::from(candidate);
            if accepts(&candidate, CandidateKind::Exists) {
                return Some(candidate);
            }
        }
        None
    }
}

pub fn directory_package_main(json: &serde_json::Value) -> Option<&str> {
    json.get("main")?
        .as_str()
        .filter(|main| !main.trim().is_empty())
}

/// Project a recorded relative import onto the directory whose main could
/// affect it. An unresolved import may have lost its manifest in this diff.
pub fn relative_import_directory(
    importer: &Path,
    specifier: &str,
    resolved: Option<&Path>,
    sources: &dyn crate::source_access::SourceAccess,
    changed: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    let stripped = strip_specifier_query_fragment(specifier);
    if !is_relative_specifier(stripped) {
        return None;
    }
    let parent = importer.parent()?;
    // A suffixed dot like `..#view` becomes relative only after stripping.
    if stripped != specifier && !specifier.contains('?') && is_relative_specifier(specifier) {
        // As in resolve_matching, a literal hash wins over fragment stripping.
        // Even an unchanged literal can hide a changed stripped directory.
        let literal = normalize_path(&parent.join(specifier));
        if recorded_file_wins(&literal, specifier, resolved) {
            return None;
        }
        if changed(&literal) {
            return Some(literal);
        }
        if resolved.is_some_and(|target| literal_directory_wins(&literal, target, sources)) {
            return None;
        }
    }
    let base = normalize_path(&parent.join(stripped));
    if !changed(&base) || recorded_file_wins(&base, stripped, resolved) {
        return None;
    }
    Some(base)
}

fn recorded_file_wins(base: &Path, specifier: &str, resolved: Option<&Path>) -> bool {
    if is_directory_relative_specifier(specifier) {
        return false;
    }
    resolved.is_some_and(|target| {
        let mut matches = |path: &Path, _| path == target;
        match explicit_extension(base) {
            Some(ext) => ImportResolver::try_explicit_extension_file(base, ext, &mut matches),
            None => ImportResolver::try_extensionless_file(base, &mut matches),
        }
        .is_some()
    })
}

fn literal_directory_wins(
    dir: &Path,
    target: &Path,
    sources: &dyn crate::source_access::SourceAccess,
) -> bool {
    let mut matches = |path: &Path, _| path == target;
    if ImportResolver::try_directory_index(dir, &mut matches).is_some() {
        return true;
    }
    // A main may point outside the literal directory. Compare the recorded
    // winner with candidates from the resolver's cached manifest.
    let manifest = dir.join("package.json");
    sources.contains_visible_path(&manifest) == Some(true)
        && sources.parse_json_path(&manifest).ok().is_some_and(|json| {
            directory_package_main(&json).is_some_and(|main| {
                ImportResolver::try_directory_main_target(dir, main, &mut matches).is_some()
            })
        })
}
