use super::{AnalysisSession, Arc, Path, PathBuf};
use no_mistakes_invocation::platform::path::canonical_prefix::{self, PrefixCache};

#[derive(Default)]
pub(super) struct PrefixMap(dashmap::DashMap<PathBuf, PathBuf, rustc_hash::FxBuildHasher>);

impl PrefixCache for PrefixMap {
    fn get(&self, dir: &Path) -> Option<PathBuf> {
        self.0.get(dir).map(|found| found.clone())
    }

    fn insert_if_absent(&self, lexical: PathBuf, canonical: PathBuf) {
        self.0.entry(lexical).or_insert(canonical);
    }
}

/// Same alias as `canonical_alias`. Delegates to `no-mistakes-invocation`
/// so Linux, macOS, and Windows CI all exercise the platform capability paths.
pub(super) fn cached_alias(
    session: &AnalysisSession,
    path: &Path,
    normalized: &Path,
) -> Option<Arc<Path>> {
    canonical_prefix::cached_alias(&session.visible_scopes().prefixes, path, normalized, || {
        session.increment("resolver.visible_canonicalize_calls", 1);
    })
    .map(Arc::<Path>::from)
}
