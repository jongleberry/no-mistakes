//! The reverse queries follow an analyzed file's imports into built-in skipped
//! folders, like `dependents` does.

use super::{ReversePrepared, Target};
use crate::codebase::dependencies::graph::{GraphFiles, SkippedImportProbe};
use crate::codebase::queries::reverse::collect_reverse_facts;
use crate::codebase::ts_resolver::TsConfigCatalog;
use crate::codebase::ts_source::facts::{TsFactMap, TsFactPlan};
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use anyhow::Result;
use std::path::PathBuf;

impl Target {
    pub(super) fn skipped_import_candidates(
        &self,
        visible_paths: &[PathBuf],
    ) -> Result<Vec<PathBuf>> {
        let mut found = crate::codebase::ts_source::discover_skipped_import_candidates(
            &self.root,
            &[],
            visible_paths,
        );
        if !found.is_empty() {
            // These queries do not otherwise read the configuration. One that
            // cannot be read leaves `skipDirectories` unknown: admit nothing.
            found = match self.config(None) {
                Ok(config) => crate::codebase::ts_source::filter_skipped_import_candidates(
                    &self.root,
                    &config.filesystem.skip_directories,
                    found,
                ),
                Err(_) => Vec::new(),
            };
        }
        // Discovery stops early once time is up.
        crate::invocation::check_timeout()?;
        Ok(found)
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
            |paths| collect_reverse_facts(self, paths, plan),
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
