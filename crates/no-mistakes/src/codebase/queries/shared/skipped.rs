//! The reverse queries follow an analyzed file's imports into built-in skipped
//! folders, like `dependents` does.

use super::{ReversePrepared, Target};
use crate::codebase::dependencies::graph::{GraphFiles, SkippedImportProbe};
use crate::codebase::queries::reverse::collect_reverse_facts;
use crate::codebase::ts_resolver::TsConfigCatalog;
use crate::codebase::ts_source::facts::{TsFactMap, TsFactPlan};
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use anyhow::Result;

impl Target {
    /// Returns the facts of the admitted files that `facts` does not cover.
    pub(crate) fn admit_skipped_imports(
        &self,
        files: &mut GraphFiles,
        catalog: &TsConfigCatalog,
        workspace: &IndexedWorkspaceMap,
        facts: &TsFactMap,
        plan: TsFactPlan,
    ) -> Result<Option<TsFactMap>> {
        if files.is_skipped_tiered_or_probed() || !files.has_skipped_candidates() {
            return Ok(None);
        }
        let has_candidate = files.has_any_skipped_import_candidate(
            &SkippedImportProbe {
                tsconfig: catalog.config_for(&self.abs_file),
                tsconfig_catalog: Some(catalog),
                workspace,
                import_resolution_cache: None,
                session: &self.session,
            },
            facts,
        );
        if !has_candidate {
            files.mark_skipped_probed();
            return Ok(None);
        }
        // These queries only read configuration when an import may reach a
        // built-in skipped folder.
        let config = self.config(self.explicit_config.as_deref())?;
        files.apply_skip_directories(&config.filesystem.skip_directories);
        // Discovery stops early once time is up.
        crate::invocation::check_timeout()?;
        if !files.has_skipped_candidates() {
            return Ok(None);
        }
        files.admit_skipped_imports_after_prescan(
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
