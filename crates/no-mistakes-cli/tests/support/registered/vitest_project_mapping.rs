use crate::codebase::rules::vitest_project_mapping::*;
use crate::codebase::rules::RuleFinding;
use crate::codebase::ts_source::VisiblePathSnapshot;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use std::path::{Path, PathBuf};

use no_mistakes_rules_testing::vitest_project_mapping::{scan_projects, VitestProject};

fn prepare_vitest_project_catalog(
    root: &Path,
    config: &NoMistakesConfig,
    snapshot: &VisiblePathSnapshot,
    tsconfig_catalog: &crate::codebase::ts_resolver::TsConfigCatalog,
) -> crate::codebase::rules::PreparedVitestProjectCatalog {
    crate::codebase::rules::prepare_vitest_project_catalog(root, config, snapshot, tsconfig_catalog)
}

mod tests;
