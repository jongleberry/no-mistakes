use super::{PreparedTestPlanInputs, PreparedTestPlanRequest};
use crate::tests::TestPlan;
use no_mistakes::codebase::dependencies::graph::{DepGraph, EdgeKind, LinkedInputs, NodeId};
use no_mistakes::codebase::ts_source::{is_under_configured_skip_directories, relative_slash_path};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct LinkedTargets {
    pub(super) inputs: Option<std::sync::Arc<LinkedInputs>>,
    aliases: HashMap<String, String>,
}

impl PreparedTestPlanInputs {
    pub(super) fn expand_links_for(
        &mut self,
        sources: &no_mistakes::codebase::ts_source::SourceStore,
        changed_files: &mut Vec<PathBuf>,
    ) -> LinkedTargets {
        let mut links = no_mistakes::fx::fx_map();
        let inventory = sources.inventory();
        for link in inventory.symlink_paths() {
            // Manual inputs already resolved their target during validation.
            // For other links the OS follows chains and rejects cycles.
            let resolved = self
                .collected
                .manual_aliases
                .get(&relative_slash_path(&self.root, link))
                .map(|target| self.root.join(target))
                .or_else(|| link.canonicalize().ok())
                .or_else(|| resolve_dangling_link(link));
            if let Some(target) = resolved.filter(|path| path.starts_with(&self.root)) {
                links.insert(link.to_path_buf(), target);
            }
        }
        if links.is_empty() || (changed_files.is_empty() && self.collected.deleted.is_empty()) {
            return LinkedTargets::default();
        }
        // File links are inventory nodes with their own reverse edges. Directory
        // descendants are resolved by consumers without expanding the change set.
        let changed: std::collections::HashSet<_> = changed_files.iter().cloned().collect();
        let mut aliases = BTreeMap::new();
        for (link, target) in &links {
            if changed.contains(target)
                && !changed.contains(link)
                && !is_under_configured_skip_directories(
                    &self.root,
                    link,
                    &self.config.filesystem.skip_directories,
                )
            {
                aliases.insert(link.clone(), relative_slash_path(&self.root, target));
            }
        }
        // Keep Git provenance and the public change inventory untouched.
        self.collected
            .authoritative_files
            .extend(aliases.keys().cloned());
        changed_files.extend(aliases.keys().cloned());
        let aliases = aliases
            .into_iter()
            .map(|(path, target)| (relative_slash_path(&self.root, &path), target))
            .collect();
        // Patch diagnostics are collected before the graph emits linked imports.
        // Both stages need the same request's bounded projection.
        let inputs = sources.plan_links.get_or_init(|| {
            std::sync::Arc::new(LinkedInputs {
                root: self.root.clone(),
                directory_links: inventory.non_file_path_entry_paths().into_iter().collect(),
                links,
                skip: self.config.filesystem.skip_directories.clone(),
            })
        });
        LinkedTargets {
            aliases,
            inputs: Some(inputs.clone()),
        }
    }
}

fn resolve_dangling_link(link: &Path) -> Option<PathBuf> {
    let raw = std::fs::read_link(link).ok()?;
    let joined = if raw.is_absolute() {
        raw
    } else {
        link.parent()?.join(raw)
    };
    // Let the OS follow links before interpreting parent components.
    let ancestor = joined.ancestors().find(|p| p.exists())?;
    let rest = joined.strip_prefix(ancestor).ok()?;
    Some(no_mistakes::codebase::ts_resolver::normalize_path(
        &ancestor.canonicalize().ok()?.join(rest),
    ))
}

impl PreparedTestPlanRequest {
    /// Python runtime reads already point to both the link and the content
    /// they read. A resolve().with_name(...) reader depends on the link but
    /// reads a sibling, so only an explicit link change should trace it.
    pub(in crate::tests) fn selection_roots<'a>(
        &self,
        graph: &DepGraph,
        changed: &'a [PathBuf],
    ) -> Cow<'a, [PathBuf]> {
        if self.linked_targets.aliases.is_empty() {
            return Cow::Borrowed(changed);
        }
        let roots = changed
            .iter()
            .filter(|path| !self.only_python_reads(graph, path))
            .cloned()
            .collect();
        Cow::Owned(roots)
    }

    fn only_python_reads(&self, graph: &DepGraph, path: &Path) -> bool {
        let name = relative_slash_path(&self.root, path);
        if !self.linked_targets.aliases.contains_key(&name)
            || self.collected.manual_aliases.contains_key(&name)
        {
            return false;
        }
        graph.dependents_of_node(&NodeId::file(path)).is_some_and(|edges| {
            edges.iter().all(|(reader, kind)| {
                *kind == EdgeKind::Resource
                    && matches!(reader, NodeId::File(file) if file.extension().is_some_and(|ext| ext == "py"))
            })
        })
    }

    // An alias added for tracing is not another changed Python source. A
    // shadowed module has no importers by design. Keep explicit reads and
    // unknown-user fallback, and never exempt an actual change to the link.
    pub(in crate::tests) fn shadowed_python_aliases(&self) -> impl Iterator<Item = String> + '_ {
        self.linked_targets.aliases.keys().filter_map(|name| {
            if self.collected.manual_aliases.contains_key(name) {
                return None;
            }
            let module = name.strip_suffix(".py")?;
            let init = self.root.join(module).join("__init__.py");
            self.sources
                .inventory()
                .id_for_path(&init)
                .map(|_| name.clone())
        })
    }

    /// Keep the lexical import walk as evidence but credit the input that
    /// triggered it, including when no test imports the target directly.
    pub(in crate::tests) fn attribute_links(&self, plan: &mut TestPlan) {
        if self.linked_targets.aliases.is_empty() {
            return;
        }
        for test in &mut plan.selected_tests {
            for reason in &mut test.reasons {
                if let Some(target) = self.linked_targets.aliases.get(&reason.changed_file) {
                    reason.changed_file.clone_from(target);
                }
            }
        }
    }
}
