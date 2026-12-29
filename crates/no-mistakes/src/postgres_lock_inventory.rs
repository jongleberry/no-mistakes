use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::rules::rule_set;
use anyhow::{Context, Result};
use no_mistakes_invocation::RepoPath;
use serde::Deserialize;
use std::path::PathBuf;

use crate::baseline_file_io as write;
pub use no_mistakes_postgres_engine::lock_inventory::{
    LockInventoryBaseline, LockInventoryBaselineSite, LockInventoryBaselineUnanalyzed,
    LockInventoryReport, LockInventorySite, LockInventoryUnanalyzedDelta, UnanalyzedLockSite,
};

#[derive(Debug, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct PostgresLockInventoryOptions {
    pub root: PathBuf,
    pub config: Option<PathBuf>,
    pub write_baseline: bool,
}

impl Default for PostgresLockInventoryOptions {
    fn default() -> Self {
        Self {
            root: PathBuf::from("."),
            config: None,
            write_baseline: false,
        }
    }
}

pub fn run(options: &PostgresLockInventoryOptions) -> Result<LockInventoryReport> {
    let root = crate::cli::resolve_root(&options.root, &std::env::current_dir()?);
    let root = crate::codebase::ts_resolver::normalize_path(&root);
    let session = AnalysisSession::new(crate::diagnostics::current());
    let visible = session.visible_paths(&root);
    let files = visible.paths_for(&root);
    let config = session.config(&root, options.config.as_deref())?;
    let lock_inventory = &rule_set::postgres().lock_inventory;
    (lock_inventory.require_standalone_application)(&config)?;
    let sources = session
        .existing_sources_for(&root)
        .expect("discovered inventory owns sources");
    let facts = crate::codebase::postgres::prepare_rule_sql_facts(
        &root,
        &files,
        std::sync::Arc::clone(&sources),
        &config,
        &[crate::codebase::rules::POSTGRES_LOCK_INVENTORY],
    )?;
    let mut report = (lock_inventory.collect_inventory)(&root, &config, &files, &sources, &facts)?;
    if options.write_baseline {
        anyhow::ensure!(
            !report.baseline_unanalyzed || report.failed_scans.is_empty(),
            "cannot rewrite lock inventory baseline while selected files could not be analyzed: {}",
            report
                .failed_scans
                .iter()
                .map(|scan| scan.file.escape_debug().to_string())
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>()
                .join(", ")
        );
        let path = RepoPath::resolve_os_path(&root, &report.baseline_file);
        let existing = match sources.read_path(&path) {
            Ok(_) => true,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
            Err(error) => return Err(error).context("read lock inventory baseline"),
        };
        anyhow::ensure!(
            existing
                || (!visible.git_index_paths_for(&root).contains(&path)
                    && !(visible.git_index_available_for(&root)
                        && write::staged_deletion(&root, &report.baseline_file)?)),
            "restore the tracked lock inventory baseline before rewriting it; a tracked baseline cannot be reinitialized"
        );
        if !report.baseline_unanalyzed {
            anyhow::ensure!(
                report.unanalyzed.is_empty(),
                "cannot rewrite lock inventory baseline while SQL is unanalyzed"
            );
        }
        anyhow::ensure!(
            !existing || (report.added.is_empty() && report.unanalyzed_added.is_empty()),
            "lock inventory baseline may only go down; remove newly added lock sites or unanalyzed SQL, or record them in the baseline after review before rewriting it"
        );
        let sites = report
            .sites
            .iter()
            .map(|site| LockInventoryBaselineSite {
                key: site.key.clone(),
                file: site.file.clone(),
                category: site.category.clone(),
            })
            .collect();
        let unanalyzed = if report.baseline_unanalyzed {
            report.unanalyzed_baseline_entries()
        } else {
            Vec::new()
        };
        let content = LockInventoryBaseline { sites, unanalyzed }.into_json_lines()?;
        write::publish_bytes(&root, &report.baseline_file, &content, existing)?;
        report.added.clear();
        report.removed.clear();
        report.unanalyzed_added.clear();
        report.unanalyzed_removed.clear();
        report.baseline_updated = true;
    }
    Ok(report)
}

#[cfg(test)]
mod tests;
