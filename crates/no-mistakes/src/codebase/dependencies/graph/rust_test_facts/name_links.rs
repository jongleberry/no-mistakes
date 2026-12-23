//! The links that only name resolution finds.
use super::super::{
    lang_config_from_options, EdgeKind, EdgeMap, GraphEdgeBuildInputs, NodeId, SourceStore,
};
use super::RustTestFacts;
use crate::codebase::analysis_session::AnalysisSession;
use crate::fx::fx_map;
use std::path::Path;
use std::sync::Arc;

impl RustTestFacts {
    /// Whether only following a name to its declaration leads from `file` to
    /// `target`. No written module path or shared name does.
    pub(crate) fn only_by_name(&self, file: &Path, target: &Path) -> bool {
        let links = self.name_links.get(file);
        links.is_some_and(|links| links.contains(target))
    }

    /// `forward` still holds one entry for every producer of a link. A second
    /// entry means that something besides name resolution found it.
    pub(in super::super) fn with_name_links(
        mut self,
        inputs: &GraphEdgeBuildInputs<'_>,
        session: &AnalysisSession,
        sources: &Arc<SourceStore>,
        forward: &EdgeMap,
    ) -> Self {
        let plan = inputs.plan;
        let Some(options) = inputs.config_options else {
            return self;
        };
        if plan.rust_test_plan || !plan.collects_language_frontends() {
            return self;
        }
        let config = lang_config_from_options(options);
        let files = inputs.graph_files.all_shared();
        let facts = session.lang_frontend_facts(inputs.root, &files, &config, sources);
        for file in facts.rust.files.values() {
            if file.named_imports.is_empty() {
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
                .insert(file.path.clone(), targets.cloned().collect());
        }
        self
    }
}
