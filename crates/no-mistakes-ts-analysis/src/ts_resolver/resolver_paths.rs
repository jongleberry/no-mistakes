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

fn resolve_specifier_forms(
    specifier: &str,
    mut resolve: impl FnMut(&str) -> Option<PathBuf>,
) -> Option<PathBuf> {
    // A fragment may be part of a literal filename. Queries always strip.
    if !specifier.contains('?') {
        if let Some(path) = resolve(specifier) {
            return Some(path);
        }
    }
    let stripped = strip_specifier_query_fragment(specifier);
    (stripped != specifier && !stripped.is_empty())
        .then(|| resolve(stripped))
        .flatten()
}

impl ImportResolver<'_> {
    /// Apply the normal extension substitution order to a local file, using
    /// the caller's inventory or declaration-only projection for membership.
    pub fn resolve_explicit_file(
        base: &Path,
        mut accepts: impl FnMut(&Path) -> bool,
    ) -> Option<PathBuf> {
        Self::try_explicit_extension_file(base, explicit_extension(base)?, &mut |path, _| {
            accepts(path)
        })
    }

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
        resolve_specifier_forms(specifier, |literal| {
            self.with_module_suffixes(accepts, |probe| {
                self.resolve_literal(literal, importing_file, &mut |p, k| probe(p, k))
            })
        })
    }

    fn resolve_literal(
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
                return self.try_directory(&target, accepts);
            }
            return self
                .try_path(&target, accepts)
                .or_else(|| self.bundler_suffix(&target, accepts));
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

    /// Try file candidates first, then the directory’s `package.json` main and index files.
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
        let file = match explicit_extension(&base) {
            Some(extension) => Self::try_explicit_extension_file(&base, extension, accepts),
            None => Self::try_extensionless_file(&base, accepts),
        };
        file.or_else(|| self.try_directory(&base, accepts))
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
