use super::{PreparedDependencies, PreparedTestPlanInputs, PreparedTestPlanRequest};
use crate::tests::TestPlan;
use no_mistakes::codebase::dependencies::graph::{DepGraph, EdgeKind, NodeId};
use no_mistakes::codebase::ts_source::{is_under_configured_skip_directories, relative_slash_path};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

impl PreparedTestPlanInputs {
    /// Project only changed paths through visible links. Directory links have
    /// no children in the inventory, so reconstruct the suffix without walking.
    pub(super) fn expand_links(
        &mut self,
        deps: &mut PreparedDependencies,
    ) -> HashMap<String, String> {
        let mut by_target: HashMap<_, Vec<_>> = HashMap::new();
        let inventory = deps.sources.inventory();
        for link in inventory.symlink_paths() {
            // Manual inputs already resolved their target during validation.
            // For other links the OS follows chains and rejects cycles.
            let resolved = self
                .collected
                .manual_aliases
                .get(&relative_slash_path(&self.root, link))
                .map(|target| self.root.join(target))
                .or_else(|| link.canonicalize().ok());
            if let Some(target) = resolved.filter(|path| path.starts_with(&self.root)) {
                by_target.entry(target).or_default().push(link);
            }
        }
        if by_target.is_empty() {
            return HashMap::new();
        }
        let mut aliases = BTreeMap::new();
        for changed in &deps.changed_files {
            let mut pending = vec![(changed.clone(), Vec::new())];
            while let Some((path, used)) = pending.pop() {
                for ancestor in path.ancestors() {
                    let Some(links) = by_target.get(ancestor) else {
                        continue;
                    };
                    for &link in links {
                        // A link to an ancestor can produce a fresh path forever.
                        // Each chain may project through a given link only once.
                        if used.contains(&link) {
                            continue;
                        }
                        let alias = if ancestor == path {
                            link.to_path_buf()
                        } else {
                            link.join(
                                path.strip_prefix(ancestor)
                                    .expect("ancestor of changed file"),
                            )
                        };
                        if aliases.contains_key(&alias)
                            || is_under_configured_skip_directories(
                                &self.root,
                                &alias,
                                &self.config.filesystem.skip_directories,
                            )
                        {
                            continue;
                        }
                        aliases.insert(alias.clone(), relative_slash_path(&self.root, changed));
                        let mut chain = used.clone();
                        chain.push(link);
                        pending.push((alias, chain));
                    }
                }
            }
        }
        // A commit may change both a link and its target.
        for input in &deps.changed_files {
            aliases.remove(input);
        }
        // Keep Git provenance and the public change inventory untouched.
        self.collected
            .authoritative_files
            .extend(aliases.keys().cloned());
        deps.changed_files.extend(aliases.keys().cloned());
        aliases
            .into_iter()
            .map(|(path, target)| (relative_slash_path(&self.root, &path), target))
            .collect()
    }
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
        if self.linked_targets.is_empty() {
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
        if !self.linked_targets.contains_key(&name)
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

    /// Keep the lexical import walk as evidence but credit the input that
    /// triggered it, including when no test imports the target directly.
    pub(in crate::tests) fn attribute_links(&self, plan: &mut TestPlan) {
        if self.linked_targets.is_empty() {
            return;
        }
        for test in &mut plan.selected_tests {
            for reason in &mut test.reasons {
                if let Some(target) = self.linked_targets.get(&reason.changed_file) {
                    reason.changed_file.clone_from(target);
                }
            }
        }
    }
}
