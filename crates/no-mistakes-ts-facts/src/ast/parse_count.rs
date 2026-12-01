use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

struct ParseCountSession {
    owner: std::thread::ThreadId,
    owner_only: bool,
    counts: HashMap<PathBuf, usize>,
}

type ParseCounts = HashMap<PathBuf, ParseCountSession>;

#[doc(hidden)]
pub struct ParseCountRegistry {
    active_sessions: AtomicUsize,
    counts: OnceLock<Mutex<ParseCounts>>,
}

impl Default for ParseCountRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ParseCountRegistry {
    pub const fn new() -> Self {
        Self {
            active_sessions: AtomicUsize::new(0),
            counts: OnceLock::new(),
        }
    }

    fn counts(&self) -> &Mutex<ParseCounts> {
        self.counts.get_or_init(|| Mutex::new(ParseCounts::new()))
    }

    pub fn begin(&self, root: &Path) {
        self.begin_session(root, false);
    }

    /// Count only parses on this thread.
    ///
    /// Sequential tests that share fixture files with other lib tests must use this
    /// so parallel threads cannot increment the session.
    pub fn begin_this_thread(&self, root: &Path) {
        self.begin_session(root, true);
    }

    fn begin_session(&self, root: &Path, owner_only: bool) {
        let mut counts = self.counts().lock().expect("parse-count mutex poisoned");
        counts.insert(
            root.to_path_buf(),
            ParseCountSession {
                owner: std::thread::current().id(),
                owner_only,
                counts: HashMap::new(),
            },
        );
        self.active_sessions.store(counts.len(), Ordering::Release);
    }

    pub fn finish(&self, root: &Path) -> HashMap<PathBuf, usize> {
        let mut counts = self.counts().lock().expect("parse-count mutex poisoned");
        let removed = counts
            .remove(root)
            .map(|session| session.counts)
            .unwrap_or_default();
        self.active_sessions.store(counts.len(), Ordering::Release);
        removed
    }

    pub fn record(&self, path: &Path) {
        if self.active_sessions.load(Ordering::Acquire) == 0 {
            return;
        }
        let mut counts = self.counts().lock().expect("parse-count mutex poisoned");
        let current_thread = std::thread::current().id();
        for (root, session) in counts.iter_mut() {
            // Synthetic parses conventionally use relative sentinel paths and may run on a
            // worker rather than the thread that opened the request observation. Only the owning
            // thread may attribute relative sentinels; observed worker parses must use paths rooted
            // in their request so parallel sessions cannot contaminate one another.
            let owns_relative_parse = path.is_relative() && session.owner == current_thread;
            let rooted = path.starts_with(root);
            if session.owner_only && session.owner != current_thread {
                continue;
            }
            if rooted || owns_relative_parse {
                *session.counts.entry(path.to_path_buf()).or_insert(0) += 1;
            }
        }
    }
}

#[cfg(any(test, feature = "parse-count"))]
static REGISTRY: ParseCountRegistry = ParseCountRegistry::new();

#[cfg(any(test, feature = "parse-count"))]
#[doc(hidden)]
pub fn begin_parse_count(root: &Path) {
    REGISTRY.begin(root);
}

/// Count only parses on this thread.
///
/// Sequential tests that share fixture files with other lib tests must use this
/// so parallel threads cannot increment the session.
#[cfg(any(test, feature = "parse-count"))]
#[doc(hidden)]
pub fn begin_parse_count_this_thread(root: &Path) {
    REGISTRY.begin_this_thread(root);
}

#[cfg(any(test, feature = "parse-count"))]
#[doc(hidden)]
pub fn finish_parse_count(root: &Path) -> HashMap<PathBuf, usize> {
    REGISTRY.finish(root)
}

#[cfg(any(test, feature = "parse-count"))]
pub(crate) fn record_parse_path(path: &Path) {
    REGISTRY.record(path);
}
