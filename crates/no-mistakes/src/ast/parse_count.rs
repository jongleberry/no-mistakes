use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

struct ParseCountSession {
    owner: std::thread::ThreadId,
    owner_only: bool,
    counts: std::collections::HashMap<PathBuf, usize>,
}

type ParseCounts = std::collections::HashMap<PathBuf, ParseCountSession>;

static ACTIVE_SESSIONS: AtomicUsize = AtomicUsize::new(0);

fn parse_counts() -> &'static std::sync::Mutex<ParseCounts> {
    static COUNTS: std::sync::OnceLock<std::sync::Mutex<ParseCounts>> = std::sync::OnceLock::new();
    COUNTS.get_or_init(|| std::sync::Mutex::new(ParseCounts::new()))
}

#[doc(hidden)]
pub fn begin_parse_count(root: &Path) {
    begin_parse_count_session(root, false);
}

#[doc(hidden)]
pub fn begin_parse_count_this_thread(root: &Path) {
    begin_parse_count_session(root, true);
}

fn begin_parse_count_session(root: &Path, owner_only: bool) {
    let mut counts = parse_counts().lock().expect("parse-count mutex poisoned");
    counts.insert(
        root.to_path_buf(),
        ParseCountSession {
            owner: std::thread::current().id(),
            owner_only,
            counts: std::collections::HashMap::new(),
        },
    );
    ACTIVE_SESSIONS.store(counts.len(), Ordering::Release);
}

#[doc(hidden)]
pub fn finish_parse_count(root: &Path) -> std::collections::HashMap<PathBuf, usize> {
    let mut counts = parse_counts().lock().expect("parse-count mutex poisoned");
    let removed = counts
        .remove(root)
        .map(|session| session.counts)
        .unwrap_or_default();
    ACTIVE_SESSIONS.store(counts.len(), Ordering::Release);
    removed
}

pub(crate) fn record_parse_path(path: &Path) {
    if ACTIVE_SESSIONS.load(Ordering::Acquire) == 0 {
        return;
    }
    let mut counts = parse_counts().lock().expect("parse-count mutex poisoned");
    let current_thread = std::thread::current().id();
    for (root, session) in counts.iter_mut() {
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
