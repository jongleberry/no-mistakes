use super::AnalysisSession;
use crate::codebase::dotnet::{
    collect_dotnet_facts_with_options, DotnetConfigProject, DotnetFactMap,
};
use crate::codebase::swift::{collect_swift_facts_with_options, SwiftFactMap};
use crate::codebase::ts_source::SourceStore;
use dashmap::mapref::entry::Entry;
use dashmap::DashMap;
use rustc_hash::FxBuildHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

struct NativeKey<C> {
    root: PathBuf,
    config: C,
    files: Arc<Vec<PathBuf>>,
    sources: Arc<SourceStore>,
}

impl<C: PartialEq> PartialEq for NativeKey<C> {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.sources, &other.sources)
            && self.root == other.root
            && self.config == other.config
            && (Arc::ptr_eq(&self.files, &other.files)
                || self.files.as_slice() == other.files.as_slice())
    }
}

impl<C: Eq> Eq for NativeKey<C> {}

impl<C: Hash> Hash for NativeKey<C> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.root.hash(state);
        self.config.hash(state);
        self.files.as_slice().hash(state);
        Arc::as_ptr(&self.sources).hash(state);
    }
}

type CacheMap<C, V> = DashMap<NativeKey<C>, Arc<OnceLock<Arc<V>>>, FxBuildHasher>;

pub(super) struct NativeFactsCache {
    swift: CacheMap<(Vec<String>, Option<String>), SwiftFactMap>,
    dotnet: CacheMap<Vec<DotnetConfigProject>, DotnetFactMap>,
}

impl NativeFactsCache {
    pub(super) fn new() -> Self {
        Self {
            swift: DashMap::with_hasher(FxBuildHasher),
            dotnet: DashMap::with_hasher(FxBuildHasher),
        }
    }

    pub(super) fn swift(
        &self,
        session: &AnalysisSession,
        root: &Path,
        files: &Arc<Vec<PathBuf>>,
        packages: &[String],
        toolchain_version: Option<&str>,
        sources: &Arc<SourceStore>,
    ) -> Arc<SwiftFactMap> {
        self.swift_with_options(
            session,
            root,
            files,
            (packages, toolchain_version),
            sources,
            false,
        )
    }

    pub(super) fn swift_with_options(
        &self,
        session: &AnalysisSession,
        root: &Path,
        files: &Arc<Vec<PathBuf>>,
        config: (&[String], Option<&str>),
        sources: &Arc<SourceStore>,
        include_invocations: bool,
    ) -> Arc<SwiftFactMap> {
        let (packages, toolchain_version) = config;
        let key = NativeKey {
            root: root.to_path_buf(),
            config: (packages.to_vec(), toolchain_version.map(str::to_owned)),
            files: Arc::clone(files),
            sources: Arc::clone(sources),
        };
        get_or_upgrade(
            &self.swift,
            key,
            include_invocations,
            |f| f.invocations_collected,
            || {
                let facts = collect_swift_facts_with_options(
                    root,
                    files,
                    packages,
                    toolchain_version,
                    Some(sources),
                    include_invocations,
                );
                session.record_work(
                    "swift_frontends.file_extractions",
                    (facts.files.len() + facts.unread_files.len()) as u64,
                );
                Arc::new(facts)
            },
        )
    }

    pub(super) fn dotnet(
        &self,
        session: &AnalysisSession,
        root: &Path,
        files: &Arc<Vec<PathBuf>>,
        projects: &[DotnetConfigProject],
        sources: &Arc<SourceStore>,
    ) -> Arc<DotnetFactMap> {
        self.dotnet_with_options(session, root, files, projects, sources, false)
    }

    pub(super) fn dotnet_with_options(
        &self,
        session: &AnalysisSession,
        root: &Path,
        files: &Arc<Vec<PathBuf>>,
        projects: &[DotnetConfigProject],
        sources: &Arc<SourceStore>,
        include_invocations: bool,
    ) -> Arc<DotnetFactMap> {
        let key = NativeKey {
            root: root.to_path_buf(),
            config: projects.to_vec(),
            files: Arc::clone(files),
            sources: Arc::clone(sources),
        };
        get_or_upgrade(
            &self.dotnet,
            key,
            include_invocations,
            |f| f.invocations_collected,
            || {
                let facts = collect_dotnet_facts_with_options(
                    root,
                    files,
                    projects,
                    Some(sources),
                    include_invocations,
                );
                session.record_work(
                    "dotnet_frontends.file_extractions",
                    (facts.files.len() + facts.unread_files.len()) as u64,
                );
                Arc::new(facts)
            },
        )
    }
}

fn get_or_upgrade<C: Eq + Hash + Clone, V>(
    cache: &CacheMap<C, V>,
    key: NativeKey<C>,
    require_invocations: bool,
    has_invocations: impl Fn(&V) -> bool,
    build: impl Fn() -> Arc<V>,
) -> Arc<V> {
    let upgrade_key = NativeKey {
        root: key.root.clone(),
        config: key.config.clone(),
        files: Arc::clone(&key.files),
        sources: Arc::clone(&key.sources),
    };
    let cell = match cache.entry(key) {
        Entry::Occupied(entry) => Arc::clone(entry.get()),
        Entry::Vacant(entry) => {
            let cell = Arc::new(OnceLock::new());
            entry.insert(Arc::clone(&cell));
            cell
        }
    };
    let cached = Arc::clone(cell.get_or_init(&build));
    if require_invocations && !has_invocations(&cached) {
        let upgraded = build();
        let cell = Arc::new(OnceLock::new());
        let _ = cell.set(Arc::clone(&upgraded));
        cache.insert(upgrade_key, cell);
        return upgraded;
    }
    cached
}
