//! The queue source files without facts, and why each one has none.
use crate::codebase::analysis_session::parsing::unread::failure;
use crate::codebase::check_facts::CheckFactMap;
use no_mistakes_ts_facts::unread::Unread;
use std::path::{Path, PathBuf};

pub(in crate::queue) struct UnreadFile {
    pub(super) path: PathBuf,
    /// The parser rejected the text when this is a syntax failure, so the text
    /// can still be searched.
    pub(super) failure: Unread,
}

/// The inputs that have no queue facts, in path order.
pub(in crate::queue) fn collect(shared: &CheckFactMap, inputs: &[PathBuf]) -> Vec<UnreadFile> {
    let mut unread = inputs
        .iter()
        .filter_map(|path| {
            Some(UnreadFile {
                path: path.clone(),
                failure: why_unread(shared, path)?,
            })
        })
        .collect::<Vec<_>>();
    unread.sort_by(|left, right| left.path.cmp(&right.path));
    unread.dedup_by(|left, right| left.path == right.path);
    unread
}

fn why_unread(shared: &CheckFactMap, path: &Path) -> Option<Unread> {
    let shown = path.display();
    let Some(facts) = shared.ts.get(path) else {
        let message = format!("missing prepared queue source facts for {shown}");
        return Some(Unread::source(message));
    };
    let operational = facts.ts.operational_error.as_deref();
    match failure(facts.parse_error.as_deref(), operational) {
        Some(failure) if failure.is_syntax() => Some(failure),
        Some(failure) => {
            let message = format!("failed to parse {shown}: {}", failure.message());
            Some(Unread::source(message))
        }
        None if facts.ts.queue_project.is_none() => {
            let message = format!("missing prepared queue facts for {shown}");
            Some(Unread::source(message))
        }
        None => None,
    }
}

impl UnreadFile {
    pub(super) fn message(&self) -> String {
        let message = self.failure.message();
        if self.failure.is_syntax() {
            format!("failed to parse {}: {message}", self.path.display())
        } else {
            message.to_string()
        }
    }
}

pub(in crate::queue) fn failures(unread: &[UnreadFile]) -> Vec<(PathBuf, String)> {
    unread
        .iter()
        .map(|file| (file.path.clone(), file.message()))
        .collect()
}
