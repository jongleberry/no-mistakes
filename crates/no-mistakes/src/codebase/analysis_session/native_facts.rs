use super::AnalysisSession;
use crate::codebase::dotnet::{
    collect_dotnet_facts_with_sources, DotnetConfigProject, DotnetFactMap,
};
use crate::codebase::swift::{collect_swift_facts_with_config, SwiftFactMap};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::schema::XcodeConfig;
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
    swift: CacheMap<(Vec<String>, Option<String>, XcodeConfig), SwiftFactMap>,
    dotnet: CacheMap<Vec<DotnetConfigProject>, DotnetFactMap>,
}

pub(super) struct SwiftFactsQuery<'a> {
    pub packages: &'a [String],
    pub toolchain_version: Option<&'a str>,
    pub xcode: &'a XcodeConfig,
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
        query: SwiftFactsQuery<'_>,
        sources: &Arc<SourceStore>,
    ) -> Arc<SwiftFactMap> {
        let key = (
            query.packages.to_vec(),
            query.toolchain_version.map(str::to_owned),
            query.xcode.clone(),
        );
        get_or_init(&self.swift, root, files, key, sources, || {
            let facts = collect_swift_facts_with_config(
                root,
                files,
                query.packages,
                query.toolchain_version,
                query.xcode,
                Some(sources),
            );
            session.record_work(
                "swift_frontends.file_extractions",
                (facts.files.len() + facts.unread_files.len()) as u64,
            );
            Arc::new(facts)
        })
    }

    pub(super) fn dotnet(
        &self,
        session: &AnalysisSession,
        root: &Path,
        files: &Arc<Vec<PathBuf>>,
        projects: &[DotnetConfigProject],
        sources: &Arc<SourceStore>,
    ) -> Arc<DotnetFactMap> {
        get_or_init(
            &self.dotnet,
            root,
            files,
            projects.to_vec(),
            sources,
            || {
                let facts = collect_dotnet_facts_with_sources(root, files, projects, Some(sources));
                session.record_work(
                    "dotnet_frontends.file_extractions",
                    (facts.files.len() + facts.unread_files.len()) as u64,
                );
                Arc::new(facts)
            },
        )
    }
}

fn get_or_init<C: Eq + Hash, V>(
    cache: &CacheMap<C, V>,
    root: &Path,
    files: &Arc<Vec<PathBuf>>,
    config: C,
    sources: &Arc<SourceStore>,
    build: impl FnOnce() -> Arc<V>,
) -> Arc<V> {
    let key = NativeKey {
        root: root.to_path_buf(),
        config,
        files: Arc::clone(files),
        sources: Arc::clone(sources),
    };
    let cell = match cache.entry(key) {
        Entry::Occupied(entry) => Arc::clone(entry.get()),
        Entry::Vacant(entry) => {
            let cell = Arc::new(OnceLock::new());
            entry.insert(Arc::clone(&cell));
            cell
        }
    };
    Arc::clone(cell.get_or_init(build))
}
