use super::*;

fn fixture_root() -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/codebase-analysis/relative-directory-main"),
    )
}

#[test]
fn resolves_relative_directory_package_main_and_fallbacks() {
    let root = fixture_root();
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths: Vec::new(),
        paths_dir: root.clone(),
        base_url: None,
    };
    let resolver = ImportResolver::new(&tsconfig).without_cache();
    let importer = root.join("main.ts");
    let cases = [
        ("./", "lib/main.js"),
        (".", "lib/main.js"),
        ("./branch", "lib/inner.js"),
        ("./branch/", "lib/inner.js"),
        ("./folder", "folder/main.js"),
        ("./folder/", "folder/main.js"),
        ("./fallback", "fallback/index.js"),
        ("./broken", "broken/index.js"),
        ("./extless", "extless/entry.ts"),
        ("./emitted", "emitted/entry.ts"),
        ("./subindex", "subindex/nested/index.js"),
        ("./no-recurse", "no-recurse/index.js"),
        ("./slashed", "slashed/nested/index.js"),
        ("./unchanged", "unchanged.ts"),
        ("./unchanged/", "unchanged/ignored.js"),
        ("./exports-only", "exports-only/index.js"),
    ];
    for (specifier, expected) in cases {
        assert_eq!(
            resolver.resolve(specifier, &importer),
            Some(root.join(expected)),
            "specifier {specifier}"
        );
    }
    assert_eq!(
        resolver.resolve("..", &root.join("folder/main.js")),
        Some(root.join("lib/main.js"))
    );
}

#[test]
fn directory_main_candidates_respect_visibility() {
    let root = fixture_root();
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths: Vec::new(),
        paths_dir: root.clone(),
        base_url: None,
    };
    let importer = root.join("main.ts");
    let mut visible: crate::fx::PathSet = [
        "main.ts",
        "branch/package.json",
        "branch/index.js",
        "lib/inner.js",
    ]
    .into_iter()
    .map(|rel| root.join(rel))
    .collect();
    let with_manifest = ImportResolver::new(&tsconfig)
        .with_visible(&visible)
        .without_cache();
    assert_eq!(
        with_manifest.resolve("./branch", &importer),
        Some(root.join("lib/inner.js"))
    );
    let candidates = with_manifest.resolution_candidates("./branch", &importer);
    assert!(candidates.contains(&root.join("lib/inner.js")));
    assert!(candidates.contains(&root.join("branch/index.js")));

    visible.remove(&root.join("branch/package.json"));
    let without_manifest = ImportResolver::new(&tsconfig)
        .with_visible(&visible)
        .without_cache();
    assert_eq!(
        without_manifest.resolve("./branch", &importer),
        Some(root.join("branch/index.js"))
    );
    let hidden_candidates = without_manifest.resolution_candidates("./branch", &importer);
    assert!(!hidden_candidates.contains(&root.join("lib/inner.js")));
}

struct CountingSources {
    reads: std::sync::atomic::AtomicUsize,
}

impl crate::source_access::SourceAccess for CountingSources {
    fn read_path(&self, path: &Path) -> crate::source_access::SourceReadOutcome {
        std::fs::read_to_string(path)
            .map(Arc::from)
            .map_err(Arc::new)
    }

    fn read_source_path(&self, path: &Path) -> crate::source_access::SourceReadOutcome {
        self.read_path(path)
    }

    fn parse_json_path(&self, path: &Path) -> crate::source_access::JsonParseOutcome {
        self.reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let content = self
            .read_path(path)
            .map_err(crate::source_access::JsonLoadError::Io)?;
        serde_json::from_str(&content)
            .map(Arc::new)
            .map_err(|error| crate::source_access::JsonLoadError::Syntax(Arc::new(error)))
    }
}

#[test]
fn directory_main_reads_manifests_through_supplied_sources() {
    let root = fixture_root();
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths: Vec::new(),
        paths_dir: root.clone(),
        base_url: None,
    };
    let sources = Arc::new(CountingSources {
        reads: std::sync::atomic::AtomicUsize::new(0),
    });
    let resolver = ImportResolver::new(&tsconfig)
        .with_sources(Arc::clone(&sources) as Arc<dyn crate::source_access::SourceAccess>)
        .without_cache();
    assert_eq!(
        resolver.resolve("./branch", &root.join("main.ts")),
        Some(root.join("lib/inner.js"))
    );
    assert_eq!(sources.reads.load(std::sync::atomic::Ordering::SeqCst), 1);
}

struct StubResolverSession;

impl ResolverSession for StubResolverSession {
    fn resolver_cache_for_visible(
        &self,
        _tsconfig: &TsConfig,
        _visible: Option<&dyn VisiblePathLookup>,
    ) -> Arc<ResolverResultCache> {
        Arc::new(ResolverResultCache::default())
    }

    fn resolver_cache_for_scope(&self, _scope: ResolverCacheScopeKey) -> Arc<ResolverResultCache> {
        Arc::new(ResolverResultCache::default())
    }

    fn normalized_visible(&self, visible: &dyn VisiblePathLookup) -> Arc<dyn VisiblePathLookup> {
        Arc::new(PreparedVisible::from_shared(visible.normalized_visible()))
    }

    fn resolver_observer(&self) -> Option<Arc<dyn crate::hooks::MetricsObserver>> {
        None
    }

    fn path_interner_arc(&self) -> Arc<crate::path_interner::PathInterner> {
        Arc::new(crate::path_interner::PathInterner::new())
    }
}

#[test]
fn scoped_resolver_with_sources_and_default_session_sources() {
    let root = fixture_root();
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths: Vec::new(),
        paths_dir: root.clone(),
        base_url: None,
    };
    let session = StubResolverSession;
    assert!(session.resolver_sources().is_none());
    let arc_session = Arc::new(StubResolverSession);
    assert!(ResolverSession::resolver_sources(&arc_session).is_none());
    let session_ref = &session;
    assert!(ResolverSession::resolver_sources(&session_ref).is_none());

    let visible: crate::fx::PathSet = ["main.ts", "branch/package.json", "lib/inner.js"]
        .into_iter()
        .map(|rel| root.join(rel))
        .collect();
    let sources = Arc::new(CountingSources {
        reads: std::sync::atomic::AtomicUsize::new(0),
    });
    let catalog = TsConfigCatalog::forced(&root, tsconfig, None);
    let scoped = ScopedImportResolver::from_visible(&catalog, &visible)
        .with_sources(Arc::clone(&sources) as Arc<dyn crate::source_access::SourceAccess>);
    assert_eq!(
        scoped.resolve("./branch", &root.join("main.ts")),
        Some(root.join("lib/inner.js"))
    );
    assert_eq!(sources.reads.load(std::sync::atomic::Ordering::SeqCst), 1);
}

fn assert_directory_resolution(specifier: &str, expected: &str) {
    let root = fixture_root();
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths: Vec::new(),
        paths_dir: root.clone(),
        base_url: None,
    };
    let resolved = ImportResolver::new(&tsconfig)
        .without_cache()
        .resolve(specifier, &root.join("main.ts"));
    assert_eq!(
        resolved
            .as_deref()
            .and_then(|path| path.strip_prefix(&root).ok()),
        Some(Path::new(expected))
    );
}

#[test]
fn directory_main_regression_extension() {
    assert_directory_resolution("./luma.js", "lib/inner.js");
}

#[test]
fn directory_main_regression_bom() {
    assert_directory_resolution("./nori", "lib/inner.js");
}

#[test]
fn directory_main_regression_file_first() {
    assert_directory_resolution("./vela.js", "vela.ts");
}
