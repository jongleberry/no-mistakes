use super::{ComponentFacts, HashMap, Path, PathBuf};
use crate::codebase::analysis_session::parsing::unread::failure;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::import_lookup::ImportInputs;
use crate::react_traits::analyze::file::analyze_program;
use crate::react_traits::analyze::link::link_components;
use no_mistakes_ts_facts::unread::Unread;
use rayon::prelude::*;
use std::sync::Arc;

/// The components of every file in the shared facts, with their children
/// resolved, and the files that have none because they are unread.
#[derive(Default)]
pub(super) struct PreparedFiles {
    pub(super) components: HashMap<PathBuf, Arc<Vec<ComponentFacts>>>,
    pub(super) unread: HashMap<PathBuf, Unread>,
}

/// Shared facts hold no components for a `.js` file with JSX, so such a file is
/// read again here.
pub(super) fn prepare(
    root: &Path,
    shared: &CheckFactMap,
    resolution: &ImportInputs<'_>,
) -> PreparedFiles {
    let lookup = resolution.lookup();
    let link = |path: &Path, components: &[ComponentFacts]| {
        Arc::new(link_components(components, root, path, &lookup))
    };
    let mut files = PreparedFiles::default();
    let mut failed = Vec::new();
    for (path, facts) in &shared.ts {
        let path = crate::codebase::ts_source::normalize_discovery_path(path);
        let operational = facts.ts.operational_error.as_deref();
        if let Some(failure) = failure(facts.parse_error.as_deref(), operational) {
            failed.push((path, failure));
        } else if let Some(analysis) = &facts.react {
            let linked = link(&path, &analysis.components);
            files.components.insert(path, linked);
        }
    }
    let read: Vec<_> = failed
        .par_iter()
        .map(|(path, failure)| {
            resolution
                .session
                .reread_program(root, path, failure, |program, text| {
                    analyze_program(path, root, text, program)
                })
        })
        .collect();
    for ((path, _), read) in failed.into_iter().zip(read) {
        match read {
            Ok(analysis) => {
                let linked = link(&path, &analysis.components);
                files.components.insert(path, linked);
            }
            Err(unread) => {
                files.unread.insert(path, unread);
            }
        }
    }
    files
}
