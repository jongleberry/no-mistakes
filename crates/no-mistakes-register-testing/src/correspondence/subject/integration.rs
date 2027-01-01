use super::{Application, EdgeKind, NodeId, Path, PathBuf};

impl Application<'_> {
    // Cargo builds the entry and its declared test modules as one target.
    // Follow only module declarations into files owned exclusively by tests.
    // Merely calling a setup helper is not evidence of a production subject.
    pub(super) fn integration_uses_local_source(
        &self,
        file: &Path,
        entry: &NodeId,
        expected: &[&Path],
    ) -> bool {
        let mut pending = vec![entry];
        let mut seen = no_mistakes_ts_facts::fx::fx_set();
        while let Some(module) = pending.pop() {
            for (target, kind, path) in self
                .graph
                .dependencies_of_node(module)
                .into_iter()
                .flatten()
                .filter_map(|(node, kind)| Some((node, kind, node.as_file()?)))
            {
                match kind {
                    EdgeKind::RustMod
                        if self.graph.rust_test_facts.explicit_test_helper(path)
                            && seen.insert(path) =>
                    {
                        pending.push(target);
                    }
                    EdgeKind::RustUse
                        if module != entry
                            && (expected.is_empty() || expected.contains(&path))
                            && self.subject_candidate(path)
                            && self.same_subject_package(file, path) =>
                    {
                        return true;
                    }
                    _ => {}
                }
            }
        }
        false
    }
    pub(super) fn has_local_rust_parent_subject(&self, file: &Path, node: &NodeId) -> bool {
        let (mut seen, mut stack) = (no_mistakes_ts_facts::fx::fx_set(), vec![node.clone()]);
        while let Some(curr) = stack.pop() {
            let mod_parents = self
                .graph
                .dependents_of_node(&curr)
                .into_iter()
                .flatten()
                .filter(|(_, kind)| **kind == EdgeKind::RustMod)
                .filter_map(|(parent, _)| parent.as_file());
            let inc_parents = curr.as_file().into_iter().flat_map(|p| {
                self.graph
                    .rust_test_facts
                    .include_parents(p)
                    .iter()
                    .map(PathBuf::as_path)
            });
            for path in mod_parents.chain(inc_parents) {
                if !self.same_subject_package(file, path) || !seen.insert(path) {
                    continue;
                }
                if self.subject_candidate(path) {
                    return true;
                }
                stack.push(NodeId::file(path));
            }
        }
        false
    }
}
