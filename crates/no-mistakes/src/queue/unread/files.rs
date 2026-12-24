//! The queue source files without facts, and why each one has none.
use crate::codebase::check_facts::CheckFactMap;
use std::path::PathBuf;

pub(in crate::queue) struct UnreadFile {
    pub(super) path: PathBuf,
    pub(super) message: String,
    /// The parser rejected the text, so the text can still be searched.
    pub(super) syntax_error: bool,
}

/// The inputs that have no queue facts, in path order.
pub(in crate::queue) fn collect(shared: &CheckFactMap, inputs: &[PathBuf]) -> Vec<UnreadFile> {
    let mut unread = inputs
        .iter()
        .filter_map(|path| {
            let shown = path.display();
            let (message, syntax_error) = match shared.ts.get(path) {
                None => (
                    format!("missing prepared queue source facts for {shown}"),
                    false,
                ),
                Some(facts) => match &facts.parse_error {
                    Some(error) => (
                        format!("failed to parse {shown}: {error}"),
                        facts.ts.operational_error.is_none(),
                    ),
                    None if facts.ts.queue_project.is_none() => {
                        (format!("missing prepared queue facts for {shown}"), false)
                    }
                    None => return None,
                },
            };
            Some(UnreadFile {
                path: path.clone(),
                message,
                syntax_error,
            })
        })
        .collect::<Vec<_>>();
    unread.sort_by(|left, right| left.path.cmp(&right.path));
    unread.dedup_by(|left, right| left.path == right.path);
    unread
}

pub(in crate::queue) fn failures(unread: &[UnreadFile]) -> Vec<(PathBuf, String)> {
    unread
        .iter()
        .map(|file| (file.path.clone(), file.message.clone()))
        .collect()
}
