use super::{ComponentFacts, HashMap, Path, PathBuf};
use crate::codebase::analysis_session::parsing::unread::failure;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::import_lookup::ImportInputs;
use crate::react_traits::analyze::link::link_file;
use no_mistakes_ts_facts::unread::Unread;
use std::sync::Arc;

/// The components of every file in the shared facts, with their children
/// resolved, and the files that have none because they are unread.
#[derive(Default)]
pub(super) struct PreparedFiles {
    pub(super) components: HashMap<PathBuf, Arc<Vec<ComponentFacts>>>,
    pub(super) unread: HashMap<PathBuf, Unread>,
    pub(super) reported: HashMap<PathBuf, usize>,
}

pub(super) fn prepare(
    root: &Path,
    shared: &CheckFactMap,
    resolution: &ImportInputs<'_>,
) -> PreparedFiles {
    let lookup = resolution.lookup();
    let mut files = PreparedFiles::default();
    for (path, facts) in &shared.ts {
        let path = crate::codebase::ts_source::normalize_discovery_path(path);
        let operational = facts.ts.operational_error.as_deref();
        if let Some(failure) = failure(facts.parse_error.as_deref(), operational) {
            files.unread.insert(path, failure);
        } else if let Some(analysis) = &facts.react {
            let linked = Arc::new(link_file(analysis, root, &path, &lookup));
            files
                .reported
                .insert(path.clone(), analysis.components.len());
            files.components.insert(path, linked);
        }
    }
    files
}
