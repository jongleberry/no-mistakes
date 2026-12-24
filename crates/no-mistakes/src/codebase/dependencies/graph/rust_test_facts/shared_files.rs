//! The files that a package compiles from the folder of another one.
use super::super::{graph_edge_sources, lang_config_from_options, GraphEdgeBuildInputs};
use super::{RustTestFacts, UnreadInclude};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::lang_frontends::{CollectedLangFacts, LangFrontendConfig};
use crate::codebase::ts_source::relative_slash_path;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The facts of the configured Rust packages. A Cargo plan reads no other
/// language, and without a package list it covers every package.
pub(in super::super) fn rust_names(
    inputs: &GraphEdgeBuildInputs<'_>,
    session: &AnalysisSession,
) -> Option<Arc<CollectedLangFacts>> {
    let plan = inputs.plan;
    let mut config = lang_config_from_options(inputs.config_options?);
    if !plan.collects_language_frontends() {
        if !plan.rust_test_plan {
            return None;
        }
        if config.rust_packages.is_empty() {
            config.rust_packages.push(".".to_string());
        }
        config = LangFrontendConfig {
            rust_packages: config.rust_packages,
            ..Default::default()
        };
    }
    if config.rust_packages.is_empty() {
        return None;
    }
    let sources = graph_edge_sources(session, inputs);
    let files = inputs.graph_files.all_shared();
    Some(session.lang_frontend_facts(inputs.root, &files, &config, &sources))
}

impl RustTestFacts {
    pub(in super::super) fn with_shared_files(
        mut self,
        facts: Option<&CollectedLangFacts>,
    ) -> Self {
        if let Some(facts) = facts {
            self.unread_includes = facts.rust.unread_includes.clone();
            let borrowed = facts.rust.compiled_by.iter();
            let borrowed =
                borrowed.map(|(file, by)| (file.clone(), by.values().cloned().collect()));
            self.borrowers = borrowed.collect();
        }
        self
    }

    pub(crate) fn unread_includes(&self) -> &[UnreadInclude] {
        &self.unread_includes
    }

    /// The packages besides its owner that compile `file`, or that cannot be
    /// proven not to. Each comes with the reason, as the rest of a sentence that
    /// starts with the file name.
    pub fn other_compilers(&self, root: &Path, file: &Path) -> Vec<(PathBuf, String)> {
        let owners = self.target_owners.files.get(file);
        let borrowers = self.borrowers.get(file).into_iter().flatten();
        let mut found: Vec<_> = borrowers
            .map(|dir| {
                let package = relative_slash_path(root, dir);
                let reason = format!("is also compiled by the package in `{package}`");
                (dir.clone(), reason)
            })
            .collect();
        for include in &self.unread_includes {
            if let Some(dir) = include.package.as_ref().filter(|_| include.can_take(file)) {
                let at = relative_slash_path(root, &include.file);
                let reason = format!("may be compiled by `{at}`: {}", include.message());
                found.push((dir.clone(), reason));
            }
        }
        let owned = |dir: &PathBuf| match owners {
            Some(owners) => owners.contains(dir),
            None => self.owner(file) == Some(dir),
        };
        found.retain(|(dir, _)| !owned(dir));
        found
    }
}
