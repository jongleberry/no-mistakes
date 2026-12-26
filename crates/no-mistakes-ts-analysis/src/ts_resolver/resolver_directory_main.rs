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
        let main = self.read_package_main(&manifest)?;
        self.try_directory_main_target(dir, &main, accepts)
    }

    fn read_package_main(&self, manifest: &Path) -> Option<String> {
        let json = match &self.sources {
            Some(sources) => sources.parse_json_path(manifest).ok()?,
            // Request-scoped callers supply a SourceStore via ResolverSession or
            // `with_sources`; standalone compatibility callers (such as `resolve_import`)
            // fall through the shared `source_access` gateway. An unreadable or malformed
            // manifest falls back to `<dir>/index.*` to match TypeScript bundler resolution.
            None => {
                // ast-grep-ignore: no-discarded-source-read
                let text = crate::source_access::read_prepared_or_open(None, manifest).ok()?;
                Arc::new(serde_json::from_str::<serde_json::Value>(&text).ok()?)
            }
        };
        directory_package_main(&json).map(str::to_owned)
    }

    fn try_directory_main_target(
        &self,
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
    changed: impl FnOnce(&Path) -> bool,
) -> Option<PathBuf> {
    let specifier = strip_specifier_query_fragment(specifier);
    if !is_relative_specifier(specifier) {
        return None;
    }
    let base = normalize_path(&importer.parent()?.join(specifier));
    if !changed(&base) {
        return None;
    }
    if !is_directory_relative_specifier(specifier) {
        // File candidates win before the directory lookup. Compare against
        // the recorded winner without probing the filesystem again.
        if explicit_extension(&base).is_some()
            || resolved.is_some_and(|target| {
                ImportResolver::try_extensionless_file(&base, &mut |path, _| path == target)
                    .is_some()
            })
        {
            return None;
        }
    }
    Some(base)
}
