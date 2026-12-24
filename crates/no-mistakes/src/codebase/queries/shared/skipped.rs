//! The reverse queries follow an analyzed file's imports into built-in skipped
//! folders, like `dependents` does.

use super::{ReversePrepared, Target};
use crate::codebase::dependencies::graph::{GraphFiles, SkippedImportProbe};
use crate::codebase::ts_resolver::TsConfigCatalog;
use crate::codebase::ts_source::facts::{TsFactContext, TsFactMap, TsFactPlan};
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use anyhow::Result;
use std::path::PathBuf;

impl Target {
    pub(super) fn skipped_import_candidates(
        &self,
        visible_paths: &[PathBuf],
    ) -> Result<Vec<PathBuf>> {
        let candidates = |skip_directories: &[String]| {
            crate::codebase::ts_source::discover_skipped_import_candidates(
                &self.root,
                skip_directories,
                visible_paths,
            )
        };
        let mut found = candidates(&[]);
        if !found.is_empty() {
            // These queries do not otherwise read the configuration. One that
            // cannot be read leaves `skipDirectories` unknown: admit nothing.
            found = match self.config(None) {
                Ok(config) => candidates(&config.filesystem.skip_directories),
                Err(_) => Vec::new(),
            };
        }
        // Discovery stops early once time is up.
        crate::invocation::check_timeout()?;
        Ok(found)
    }

    pub(crate) fn collect_reverse_facts(&self, files: &[PathBuf], plan: TsFactPlan) -> TsFactMap {
        crate::codebase::ts_source::facts::collect_ts_facts_with_context_sources_and_session(
            &self.session,
            files,
            plan,
            &TsFactContext::default(),
            &self.sources,
        )
    }

    /// Returns the facts of the admitted files that `facts` does not cover.
    pub(crate) fn admit_skipped_imports(
        &self,
        files: &mut GraphFiles,
        catalog: &TsConfigCatalog,
        workspace: &IndexedWorkspaceMap,
        facts: &TsFactMap,
        plan: TsFactPlan,
    ) -> Result<Option<TsFactMap>> {
        files.admit_skipped_imports(
            SkippedImportProbe {
                tsconfig: catalog.config_for(&self.abs_file),
                tsconfig_catalog: Some(catalog),
                workspace,
                import_resolution_cache: None,
                session: &self.session,
            },
            facts,
            |paths| self.collect_reverse_facts(paths, plan),
        )
    }
}

impl ReversePrepared {
    pub(crate) fn admit_skipped_imports(
        &mut self,
        target: &Target,
        facts: &TsFactMap,
        plan: TsFactPlan,
    ) -> Result<Option<TsFactMap>> {
        target.admit_skipped_imports(
            &mut self.graph_files,
            &self.tsconfig_catalog,
            &self.workspace,
            facts,
            plan,
        )
    }
}
