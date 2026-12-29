const EXPLICIT_EXTENSIONS: &[&str] = &[
    "mts", "ts", "tsx", "mjs", "js", "jsx", "cjs", "cts", "json", "css", "scss", "sass", "less",
    "svg", "png", "jpg", "jpeg", "gif", "webp", "avif", "txt", "wasm", "woff", "woff2", "ttf",
    "otf", "mp4", "webm", "pdf", "yaml", "yml", "mdx", "graphql", "sql",
];

pub(crate) fn strip_specifier_query_fragment(specifier: &str) -> &str {
    // Preserve leading `#` for Node.js subpath `#imports`; strip only trailing
    // `?query` or `#fragment` suffixes.
    if let Some(rest) = specifier.strip_prefix('#') {
        rest.find(['?', '#'])
            .map_or(specifier, |index| &specifier[..=index])
    } else {
        specifier.split(['?', '#']).next().unwrap_or(specifier)
    }
}

/// True when `specifier` carried a bundler `?query` or `#fragment` suffix that
/// was stripped to reach `resolved` rather than matching part of its filename.
pub fn is_stripped_query_or_fragment(specifier: &str, resolved: &Path) -> bool {
    let stripped = strip_specifier_query_fragment(specifier);
    if stripped == specifier {
        return false;
    }
    let suffix = &specifier[stripped.len()..];
    if suffix.starts_with('?') {
        return true;
    }
    !resolved
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.contains(suffix))
}

fn explicit_extension(path: &Path) -> Option<&str> {
    path.extension()
        .and_then(|ext| ext.to_str())
        .filter(|ext| EXPLICIT_EXTENSIONS.contains(ext))
}

pub fn has_explicit_non_source_extension(path: &Path) -> bool {
    let stripped = path.to_str().map(strip_specifier_query_fragment);
    let path = stripped.map(Path::new).unwrap_or(path);
    explicit_extension(path).is_some() && !no_mistakes_ts_facts::extract::is_indexable(path)
}

fn is_relative_specifier(specifier: &str) -> bool {
    matches!(specifier, "." | "..") || specifier.starts_with("./") || specifier.starts_with("../")
}

/// Bare names can match paths or baseUrl. Relative names with a recognized
/// extension may need the bundler fallback when ordinary lookup misses.
pub fn specifier_reads_config(
    specifier: &str,
    importer: &Path,
    visible: &dyn VisiblePathLookup,
) -> bool {
    let path = Path::new(strip_specifier_query_fragment(specifier));
    if !is_relative_specifier(specifier) {
        return !path.is_absolute();
    }
    let Some(extension) = explicit_extension(path) else {
        return false;
    };
    let base = normalize_path(&importer.with_file_name(path));
    !visible.contains_visible(&base)
        && !literal_asset_exists(&base)
        && !emitted_source_candidates(extension)
            .iter()
            .chain(emitted_fallback_candidates(extension))
            .any(|suffix| visible.contains_visible(&base.with_extension(&suffix[1..])))
}

fn literal_asset_exists(path: &Path) -> bool {
    !no_mistakes_ts_facts::extract::is_indexable(path) && path.is_file()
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

impl ImportResolver<'_> {
    // Bundler mode may append a suffix to the whole basename after the
    // literal file and emitted-source substitutions have both missed.
    fn bundler_suffix(
        &self,
        target: &Path,
        accepts: &mut impl FnMut(&Path, CandidateKind) -> bool,
    ) -> Option<PathBuf> {
        if !self.bundler || !matches!(self.policy, ImportResolutionPolicy::Standard) {
            return None;
        }
        Self::suffix_candidate(target, accepts)
    }

    fn suffix_candidate(
        target: &Path,
        accepts: &mut impl FnMut(&Path, CandidateKind) -> bool,
    ) -> Option<PathBuf> {
        explicit_extension(target)?;
        let base = normalize_path(target);
        // An ignored asset is outside the inventory but still loads literally.
        if literal_asset_exists(&base) {
            return None;
        }
        [".ts", ".tsx", ".js", ".jsx", ".d.ts"]
            .into_iter()
            .find_map(|suffix| {
                let mut name = base.as_os_str().to_owned();
                name.push(suffix);
                let candidate = PathBuf::from(name);
                accepts(&candidate, CandidateKind::File).then_some(candidate)
            })
    }
}
