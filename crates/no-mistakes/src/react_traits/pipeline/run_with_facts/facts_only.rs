use super::files::PreparedFiles;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::import_lookup::ImportInputs;
use crate::imports::relative_string;
use crate::react_traits::report::types::{AggregatedFacts, ComponentFacts, FileConfig, Reported};
use anyhow::Result;
use no_mistakes_ts_facts::unread::Unread;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The normal prepared-facts analysis path intentionally has no suppression
/// locations. Those private sidecars are constructed only for aggregate check
/// accounting in the sibling pipeline.
pub(super) fn run(
    root: &Path,
    file_config: &FileConfig,
    targets: &[String],
    shared: &CheckFactMap,
    resolution: &ImportInputs<'_>,
) -> Result<Reported<ComponentFacts>> {
    let root = crate::codebase::ts_source::normalize_discovery_path(root);
    let files = super::target_files(&root, file_config, targets, shared.files())?;
    let PreparedFiles {
        components: file_cache,
        reported,
        unread,
    } = super::files::prepare(&root, shared, resolution);
    let child_path_index = super::child_path_index(&root, &file_cache);
    let name = |path: &Path, failure: &Unread| failure.at(relative_string(&root, path));
    let mut incomplete_files = BTreeSet::new();
    let mut unjudged_files = Vec::new();
    let mut all_results = Vec::new();
    for file in files {
        if let Some(failure) = unread.get(&file) {
            let failure = name(&file, failure);
            unjudged_files.push(failure.file.clone());
            incomplete_files.insert(failure);
            continue;
        }
        let Some(components) = file_cache.get(&file) else {
            continue;
        };
        for mut facts in components[..reported[&file]].iter().cloned() {
            let mut agg =
                aggregate_children(&facts, &file_cache, &child_path_index, &mut HashSet::new());
            if !unread.is_empty() {
                agg.incomplete_files.extend(
                    super::prerequisites::child_failures(
                        &facts,
                        &root,
                        &file_cache,
                        &child_path_index,
                        &unread,
                    )
                    .iter()
                    .map(|(path, failure)| name(path, failure)),
                );
            }
            agg.incomplete_files.sort();
            agg.incomplete_files.dedup();
            incomplete_files.extend(agg.incomplete_files.iter().cloned());
            if agg != AggregatedFacts::default() {
                facts.inherited_from_children = Some(agg);
            }
            all_results.push(facts);
        }
    }
    Ok(Reported {
        items: all_results,
        incomplete_files: incomplete_files.into_iter().collect(),
        unjudged_files,
    })
}

fn aggregate_children(
    facts: &ComponentFacts,
    file_cache: &HashMap<PathBuf, std::sync::Arc<Vec<ComponentFacts>>>,
    child_path_index: &HashMap<String, PathBuf>,
    visited: &mut HashSet<String>,
) -> AggregatedFacts {
    let mut agg = facts.inherited_from_children.clone().unwrap_or_default();
    for child_ref in &facts.children {
        let key = format!("{}#{}", child_ref.file, child_ref.name);
        if !visited.insert(key) {
            continue;
        }
        let child_facts = super::lookup_child_component(child_ref, file_cache, child_path_index);
        if let Some(child_facts) = child_facts {
            merge_component(&mut agg, child_facts);
            let child_agg = aggregate_children(child_facts, file_cache, child_path_index, visited);
            merge_aggregate(&mut agg, &child_agg);
        }
    }
    agg
}

fn merge_component(agg: &mut AggregatedFacts, facts: &ComponentFacts) {
    agg.has_state |= facts.has_state;
    agg.has_props |= facts.has_props;
    agg.passes_props |= facts.passes_props;
    agg.uses_memo |= facts.uses_memo;
    agg.uses_context_provider |= facts.uses_context_provider;
    agg.uses_suspense |= facts.uses_suspense;
    agg.has_fetch |= !facts.fetches.is_empty();
}

fn merge_aggregate(agg: &mut AggregatedFacts, child: &AggregatedFacts) {
    agg.incomplete_files
        .extend(child.incomplete_files.iter().cloned());
    agg.has_state |= child.has_state;
    agg.has_fetch |= child.has_fetch;
    agg.uses_suspense |= child.uses_suspense;
    agg.uses_context_provider |= child.uses_context_provider;
    agg.uses_memo |= child.uses_memo;
    agg.has_props |= child.has_props;
    agg.passes_props |= child.passes_props;
}
