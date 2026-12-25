use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::import_lookup::ImportLookup;
use crate::codebase::ts_source::facts::react_analysis::component::find_component;
use crate::imports::relative_string;
use crate::react_traits::analyze::file::analyze_file;
use crate::react_traits::analyze::link::link_components;
use crate::react_traits::report::types::{AggregatedFacts, ComponentFacts};
use no_mistakes_ts_facts::unread::IncompleteFile;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// What analyzing a child file on demand needs.
pub(super) struct ChildInputs<'a> {
    pub(super) visible_files: &'a crate::fx::PathSet,
    pub(super) sources: Option<&'a crate::codebase::ts_source::SourceStore>,
    pub(super) lookup: &'a ImportLookup<'a>,
    pub(super) session: &'a AnalysisSession,
    pub(super) unread: &'a RefCell<UnreadFiles>,
}

/// The files of this run that could not be read or parsed.
pub(super) type UnreadFiles = HashMap<PathBuf, IncompleteFile>;

/// What `facts` inherits from the components it renders. A child in an unread
/// file adds its file to `incomplete_files`, and nothing else.
pub(super) fn aggregate_children_inner(
    facts: &ComponentFacts,
    file_cache: &mut HashMap<PathBuf, Vec<ComponentFacts>>,
    root: &Path,
    inputs: &ChildInputs<'_>,
    visited: &mut HashSet<String>,
) -> AggregatedFacts {
    let mut agg = AggregatedFacts::default();
    for child_ref in &facts.children {
        let key = format!("{}#{}", child_ref.file, child_ref.name);
        if visited.contains(&key) {
            continue;
        }
        visited.insert(key);
        let child_path = crate::codebase::ts_resolver::normalize_path(
            &no_mistakes_invocation::RepoPath::resolve_os_path(root, &child_ref.file),
        );
        if !inputs.visible_files.contains(&child_path) {
            continue;
        }
        // Analyze on-demand and cache so repeated child refs avoid redundant parsing (Cgv-B).
        if !file_cache.contains_key(&child_path) {
            if let Some(unread) = inputs.unread.borrow().get(&child_path) {
                agg.incomplete_files.push(unread.clone());
                continue;
            }
            match analyze_file(&child_path, root, inputs.sources, inputs.session) {
                Ok(analysis) => {
                    let components =
                        link_components(&analysis.components, root, &child_path, inputs.lookup);
                    file_cache.insert(child_path.clone(), components);
                }
                Err(unread) => {
                    let unread = unread.at(relative_string(root, &child_path));
                    agg.incomplete_files.push(unread.clone());
                    inputs.unread.borrow_mut().insert(child_path, unread);
                    continue;
                }
            }
        }
        // Clone only the matching component (not the whole Vec) so the borrow of
        // file_cache is dropped before the recursive mutable borrow in aggregate_children.
        let child_facts_opt = file_cache
            .get(&child_path)
            .and_then(|comps| find_component(comps, &child_ref.name))
            .cloned();
        if let Some(child_facts) = child_facts_opt {
            agg.has_state |= child_facts.has_state;
            agg.has_props |= child_facts.has_props;
            agg.passes_props |= child_facts.passes_props;
            agg.uses_memo |= child_facts.uses_memo;
            agg.uses_context_provider |= child_facts.uses_context_provider;
            agg.uses_suspense |= child_facts.uses_suspense;
            agg.has_fetch |= !child_facts.fetches.is_empty();
            let child_agg =
                aggregate_children_inner(&child_facts, file_cache, root, inputs, visited);
            agg.has_state |= child_agg.has_state;
            agg.has_fetch |= child_agg.has_fetch;
            agg.uses_suspense |= child_agg.uses_suspense;
            agg.uses_context_provider |= child_agg.uses_context_provider;
            agg.uses_memo |= child_agg.uses_memo;
            agg.has_props |= child_agg.has_props;
            agg.passes_props |= child_agg.passes_props;
            agg.incomplete_files.extend(child_agg.incomplete_files);
        }
    }
    agg.incomplete_files.sort();
    agg.incomplete_files.dedup();
    agg
}
