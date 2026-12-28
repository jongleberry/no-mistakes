//! The links that only name resolution finds.
use super::super::{EdgeKind, EdgeMap, GraphEdgeBuildInputs, NodeId};
use super::shared_files::RustNames;
use super::RustTestFacts;
use crate::fx::fx_map;
use std::path::Path;

impl RustTestFacts {
    /// Whether only following a name to its declaration, or to an `impl` in
    /// another package, leads from `file` to `target`. No written module path or
    /// shared name does.
    #[doc(hidden)]
    pub fn only_by_name(&self, file: &Path, target: &Path) -> bool {
        let links = self.name_links.get(file);
        links.is_some_and(|links| links.contains(target))
    }

    /// `forward` still holds one entry for every producer of a link. A second
    /// entry means that something besides name resolution found it.
    pub(in super::super) fn with_name_links(
        mut self,
        inputs: &GraphEdgeBuildInputs<'_>,
        names: Option<&RustNames>,
        forward: &EdgeMap,
    ) -> Self {
        let Some(facts) = names
            .map(RustNames::facts)
            .filter(|_| !inputs.plan.rust_test_plan)
        else {
            return self;
        };
        let mut links_beyond = super::super::links_beyond_modules(facts);
        for file in facts.files.values() {
            let beyond = links_beyond.remove(file.path.as_path()).unwrap_or_default();
            if file.named_imports.is_empty() && beyond.is_empty() {
                continue;
            }
            let mut producers = fx_map();
            let node = NodeId::file_in(&inputs.interner, &file.path);
            for (target, kind) in forward.get(&node).into_iter().flatten() {
                if let (EdgeKind::RustUse, Some(target)) = (kind, target.as_file()) {
                    *producers.entry(target).or_insert(0) += 1;
                }
            }
            let targets = file.named_imports.iter();
            let targets = targets.filter(|target| producers.get(target.as_path()) == Some(&1));
            self.name_links
                .insert(file.path.clone(), targets.cloned().chain(beyond).collect());
        }
        self
    }
}
