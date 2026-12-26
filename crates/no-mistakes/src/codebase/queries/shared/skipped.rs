//! The reverse queries follow an analyzed file's imports into built-in skipped
//! folders, like `dependents` does. Imports into build-output folders are
//! followed only when `filesystem.followBuildOutput` is `true`, and otherwise
//! counted once for the query diagnostic.

use super::{ReversePrepared, Target};
use crate::codebase::dependencies::graph::{
    GraphFiles, OmittedBuildOutputProbe, SkippedImportProbe,
};
use crate::codebase::queries::reverse::collect_reverse_facts;
use crate::codebase::ts_resolver::TsConfigCatalog;
use crate::codebase::ts_source::facts::{TsFactMap, TsFactPlan};
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use anyhow::Result;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(crate) struct SkippedAdmission {
    pub(crate) admitted: Option<TsFactMap>,
    pub(crate) omitted_build_output_imports: usize,
}

impl Target {
    /// Returns the facts of admitted files that `facts` does not cover and the
    /// number of non-computed imports into withheld build-output folders.
    pub(crate) fn admit_skipped_imports(
        &self,
        files: &mut GraphFiles,
        catalog: &TsConfigCatalog,
        workspace: &IndexedWorkspaceMap,
        facts: &TsFactMap,
        plan: TsFactPlan,
    ) -> Result<SkippedAdmission> {
        if files.is_skipped_tiered_or_probed() || !files.has_any_skipped_or_withheld_candidates() {
            return Ok(SkippedAdmission::default());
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
            return Ok(SkippedAdmission::default());
        }
        // These queries only read configuration when an import may reach a
        // built-in skipped folder.
        let config = self.config(self.explicit_config.as_deref())?;
        files.apply_filesystem_config(
            &config.filesystem.skip_directories,
            config.filesystem.follow_build_output,
        );
        // Discovery stops early once time is up.
        crate::invocation::check_timeout()?;
        let tsconfig = catalog.config_for(&self.abs_file);
        let admitted = if files.has_skipped_candidates() {
            files.admit_skipped_imports(
                SkippedImportProbe {
                    tsconfig,
                    tsconfig_catalog: Some(catalog),
                    workspace,
                    import_resolution_cache: None,
                    session: &self.session,
                },
                facts,
                |paths| collect_reverse_facts(self, paths, plan),
            )?
        } else {
            None
        };
        let omitted_build_output_imports = if files.withheld_build_output_mask() != 0 {
            let probe = OmittedBuildOutputProbe {
                tsconfig,
                tsconfig_catalog: Some(catalog),
                workspace,
                import_resolution_cache: None,
                session: &self.session,
            };
            let with_facts = |path: &Path,
                              visit: &mut dyn FnMut(
                &crate::codebase::ts_source::facts::TsFileFacts,
            )| {
                if let Some(file) = admitted
                    .as_ref()
                    .and_then(|map| map.get(path))
                    .or_else(|| facts.get(path))
                {
                    visit(file);
                }
            };
            files.count_omitted_build_output_imports(
                files.indexable().iter().map(PathBuf::as_path),
                &probe,
                with_facts,
            )
        } else {
            0
        };
        Ok(SkippedAdmission {
            admitted,
            omitted_build_output_imports,
        })
    }
}

impl ReversePrepared {
    pub(crate) fn admit_skipped_imports(
        &mut self,
        target: &Target,
        facts: &TsFactMap,
        plan: TsFactPlan,
    ) -> Result<SkippedAdmission> {
        target.admit_skipped_imports(
            &mut self.graph_files,
            &self.tsconfig_catalog,
            &self.workspace,
            facts,
            plan,
        )
    }
}
