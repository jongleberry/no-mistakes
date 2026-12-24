use crate::codebase::import_lookup::ImportLookup;
use crate::react_traits::analyze::file::analyze_file;
use crate::react_traits::analyze::link::link_components;
use crate::react_traits::report::types::{AggregatedFacts, ComponentFacts};
use anyhow::Result;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// What analyzing a child file on demand needs.
pub(super) struct ChildInputs<'a> {
    pub(super) visible_files: &'a crate::fx::PathSet,
    pub(super) sources: Option<&'a crate::codebase::ts_source::SourceStore>,
    pub(super) lookup: &'a ImportLookup<'a>,
}

/// Fails when a component rendered below `facts` is in a file that does not
/// parse.
pub(super) fn aggregate_children_inner(
    facts: &ComponentFacts,
    file_cache: &mut HashMap<PathBuf, Vec<ComponentFacts>>,
    root: &Path,
    inputs: &ChildInputs<'_>,
    visited: &mut HashSet<String>,
) -> Result<AggregatedFacts> {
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
            let analysis = analyze_file(&child_path, root, inputs.sources)?;
            let components =
                link_components(&analysis.components, root, &child_path, inputs.lookup);
            file_cache.insert(child_path.clone(), components);
        }
        // Clone only the matching component (not the whole Vec) so the borrow of
        // file_cache is dropped before the recursive mutable borrow in aggregate_children.
        let child_facts_opt = file_cache
            .get(&child_path)
            .and_then(|comps| comps.iter().find(|c| c.name == child_ref.name))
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
                aggregate_children_inner(&child_facts, file_cache, root, inputs, visited)?;
            agg.has_state |= child_agg.has_state;
            agg.has_fetch |= child_agg.has_fetch;
            agg.uses_suspense |= child_agg.uses_suspense;
            agg.uses_context_provider |= child_agg.uses_context_provider;
            agg.uses_memo |= child_agg.uses_memo;
            agg.has_props |= child_agg.has_props;
            agg.passes_props |= child_agg.passes_props;
        }
    }
    Ok(agg)
}
