use super::{PreparedDependencies, PreparedTestPlanInputs, PreparedTestPlanRequest};
use crate::tests::TestPlan;
use no_mistakes::codebase::ts_source::{is_under_configured_skip_directories, relative_slash_path};
use std::collections::{BTreeMap, HashMap};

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
            for ancestor in changed.ancestors() {
                let Some(links) = by_target.get(ancestor) else {
                    continue;
                };
                for link in links {
                    let alias = if ancestor == changed {
                        link.to_path_buf()
                    } else {
                        link.join(
                            changed
                                .strip_prefix(ancestor)
                                .expect("ancestor of changed file"),
                        )
                    };
                    if !is_under_configured_skip_directories(
                        &self.root,
                        &alias,
                        &self.config.filesystem.skip_directories,
                    ) {
                        aliases.insert(alias, relative_slash_path(&self.root, changed));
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
