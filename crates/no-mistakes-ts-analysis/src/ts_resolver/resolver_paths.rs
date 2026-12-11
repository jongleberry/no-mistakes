#[derive(Clone, Copy)]
enum CandidateKind {
    File,
    Exists,
}

impl CandidateKind {
    fn matches(self, resolver: &ImportResolver<'_>, path: &Path) -> bool {
        resolver
            .visible
            .as_ref()
            .map(|visible| visible.contains_visible(path))
            .unwrap_or_else(|| match self {
                Self::File => path.is_file(),
                Self::Exists => path.exists(),
            })
    }
}

impl<'a> ImportResolver<'a> {
    fn resolve_uncached(&self, specifier: &str, importing_file: &Path) -> Option<PathBuf> {
        self.resolve_matching(specifier, importing_file, &mut |path, kind| {
            kind.matches(self, path)
        })
    }

    fn resolve_matching(
        &self,
        specifier: &str,
        importing_file: &Path,
        accepts: &mut impl FnMut(&Path, CandidateKind) -> bool,
    ) -> Option<PathBuf> {
        let specifier_path = Path::new(specifier);
        if specifier_path.is_absolute() {
            return self.try_path(specifier_path, accepts);
        }
        let is_relative = match self.policy {
            ImportResolutionPolicy::Standard => is_relative_specifier(specifier),
            ImportResolutionPolicy::QueueCompatibility { .. } => specifier.starts_with('.'),
        };
        if is_relative {
            let dir = importing_file.parent()?;
            let target = dir.join(specifier);
            if matches!(self.policy, ImportResolutionPolicy::Standard)
                && is_directory_relative_specifier(specifier)
            {
                return Self::try_directory_index(&target, accepts);
            }
            return self.try_path(&target, accepts);
        }

        for (capture, replacements) in self.matching_aliases(specifier) {
            for replacement in replacements {
                let resolved = replacement.replace('*', &capture);
                let base = self
                    .tsconfig()
                    .base_url
                    .as_ref()
                    .unwrap_or(&self.tsconfig().paths_dir)
                    .join(&resolved);
                if let Some(path) = self.try_path(&base, accepts) {
                    return Some(path);
                }
            }
        }

        if let Some(base_url) = &self.tsconfig().base_url {
            if let Some(path) = self.try_path(&base_url.join(specifier), accepts) {
                return Some(path);
            }
        }

        if let ImportResolutionPolicy::QueueCompatibility { root } = self.policy {
            return self.try_path(&RepoPath::resolve_os_path(root, specifier), accepts);
        }

        None
    }

    /// Try `base` as-is, then with each known extension appended, then as an index file.
    fn try_path(
        &self,
        base: &Path,
        accepts: &mut impl FnMut(&Path, CandidateKind) -> bool,
    ) -> Option<PathBuf> {
        if matches!(
            self.policy,
            ImportResolutionPolicy::QueueCompatibility { .. }
        ) {
            return Self::try_queue_compatibility_path(base, accepts);
        }
        let base = normalize_path(base);
        if let Some(extension) = explicit_extension(&base) {
            // NodeNext/ESM: for an emitted `.js`/`.mjs`/`.cjs` specifier:
            // 1. TypeScript source (`.ts`/`.tsx`/`.mts`/`.cts`) — highest priority.
            // 2. Literal file — takes precedence over `.jsx` and declarations.
            // 3. `.jsx`/`.d.*` fallbacks — only when the literal file is absent.
            if let Some(source) =
                Self::try_extensions(&base, emitted_source_candidates(extension), accepts)
            {
                return Some(source);
            }
            if accepts(&base, CandidateKind::File) {
                return Some(base);
            }
            return Self::try_extensions(&base, emitted_fallback_candidates(extension), accepts);
        }
        if accepts(&base, CandidateKind::File) {
            return Some(base);
        }
        for extension in EXTENSIONS {
            let mut candidate = base.as_os_str().to_os_string();
            candidate.push(extension);
            let candidate = PathBuf::from(candidate);
            if accepts(&candidate, CandidateKind::Exists) {
                return Some(candidate);
            }
        }

        Self::try_directory_index(&base, accepts)
    }

    fn try_directory_index(
        base: &Path,
        accepts: &mut impl FnMut(&Path, CandidateKind) -> bool,
    ) -> Option<PathBuf> {
        let base = normalize_path(base);
        for extension in EXTENSIONS {
            let candidate = base.join(format!("index{extension}"));
            if accepts(&candidate, CandidateKind::Exists) {
                return Some(candidate);
            }
        }
        None
    }

    fn try_queue_compatibility_path(
        base: &Path,
        accepts: &mut impl FnMut(&Path, CandidateKind) -> bool,
    ) -> Option<PathBuf> {
        const QUEUE_EXTENSIONS: &[&str] = &["mts", "ts", "tsx", "mjs", "js", "jsx", "cjs", "cts"];
        let base = normalize_path(base);
        if is_queue_source(&base) && accepts(&base, CandidateKind::File) {
            return Some(base);
        }
        for extension in QUEUE_EXTENSIONS {
            let with_extension = if is_queue_source(&base) {
                base.with_extension(extension)
            } else {
                let mut path = base.as_os_str().to_os_string();
                path.push(format!(".{extension}"));
                PathBuf::from(path)
            };
            if accepts(&with_extension, CandidateKind::File) {
                return Some(with_extension);
            }
            let index = base.join(format!("index.{extension}"));
            if accepts(&index, CandidateKind::File) {
                return Some(index);
            }
        }
        None
    }

    fn try_extensions(
        base: &Path,
        extensions: &[&str],
        accepts: &mut impl FnMut(&Path, CandidateKind) -> bool,
    ) -> Option<PathBuf> {
        extensions.iter().find_map(|extension| {
            let candidate = base.with_extension(extension.trim_start_matches('.'));
            accepts(&candidate, CandidateKind::Exists).then_some(candidate)
        })
    }
}

fn is_relative_specifier(specifier: &str) -> bool {
    matches!(specifier, "." | "..") || specifier.starts_with("./") || specifier.starts_with("../")
}

fn is_directory_relative_specifier(specifier: &str) -> bool {
    matches!(specifier, "." | "..") || specifier.ends_with('/')
}

fn is_queue_source(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|extension| extension.to_str()),
        Some("mts" | "ts" | "tsx" | "mjs" | "js" | "jsx" | "cjs" | "cts")
    )
}
