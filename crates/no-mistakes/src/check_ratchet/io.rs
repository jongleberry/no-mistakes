mod coverage;

use super::{BaselineCoverage, BaselineDocument, BaselineReport, BaselineSite};
use crate::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use anyhow::{ensure, Context, Result};
use no_mistakes_rule_kernel::baseline::relative_baseline_path;
use no_mistakes_rule_kernel::check_ratchet::{validate, Coverage};
use std::path::{Path, PathBuf};

pub struct BaselineRun {
    root: PathBuf,
    file: String,
    baseline: Option<BaselineDocument>,
    write: bool,
}

impl BaselineRun {
    pub fn load(
        root: &Path,
        sources: &SourceStore,
        visible: &VisiblePathSnapshot,
        file: Option<&str>,
        write: bool,
    ) -> Result<Option<Self>> {
        let Some(file) = file else {
            ensure!(
                !write,
                "check --write-baseline requires baselineRatchet in the repository config"
            );
            return Ok(None);
        };
        let relative = relative_baseline_path("baselineRatchet", "file", file)?;
        let path = crate::config::resolve(root, &relative);
        crate::baseline_file_io::ensure_outside_git_metadata(&relative)?;
        let exists = crate::baseline_file_io::check_path(root, &path)?;
        ensure_allowed_destination(root, &path)?;
        let context = || format!("read check baseline `{file}`");
        let baseline = if exists {
            let raw = sources.read_path(&path).with_context(context)?;
            let baseline: BaselineDocument = serde_json::from_str(&raw).with_context(context)?;
            validate(&baseline).with_context(context)?;
            Some(baseline)
        } else {
            ensure!(
                write,
                "check baseline `{file}` is missing; run no-mistakes check --write-baseline"
            );
            ensure!(
                !visible.git_index_paths_for(root).contains(&path)
                    && !(visible.git_index_available_for(root)
                        && crate::baseline_file_io::staged_deletion(
                            root,
                            &no_mistakes_invocation::RepoPath::slash_os_display(&relative),
                        )?),
                "restore the tracked check baseline before rewriting it"
            );
            None
        };
        Ok(Some(Self {
            root: root.to_path_buf(),
            file: file.to_owned(),
            baseline,
            write,
        }))
    }

    pub fn finish(
        self,
        sites: Vec<BaselineSite>,
        coverage: BaselineCoverage,
    ) -> Result<BaselineReport> {
        let existing = self.baseline.is_some();
        let baseline = self
            .baseline
            .map_or_else(Vec::new, |baseline| baseline.entries);
        let (mut report, unchecked) =
            BaselineReport::compare(self.file.clone(), baseline, sites, &coverage);
        if self.write {
            ensure!(
                coverage.is_complete(),
                "cannot write the check baseline without enabled checks and a complete report"
            );
            let doc = report.document(!existing, unchecked);
            validate(&doc)?;
            let relative = relative_baseline_path("baselineRatchet", "file", &self.file)?;
            let path = crate::config::resolve(&self.root, &relative);
            ensure_allowed_destination(&self.root, &path)?;
            crate::baseline_file_io::publish(&self.root, &self.file, &doc, existing)?;
            report = if existing {
                report.mark_refresh_written()
            } else {
                report.mark_initial_write(doc.entries, &coverage)
            };
        }
        Ok(report)
    }
}

fn ensure_allowed_destination(root: &Path, path: &Path) -> Result<()> {
    let canonical_root = root.canonicalize().context("resolve repository root")?;
    let canonical_path = crate::baseline_file_io::resolved_destination(root, path)?;
    let canonical_relative = canonical_path
        .strip_prefix(&canonical_root)
        .context("baseline file must stay inside the repository")?;
    crate::baseline_file_io::ensure_outside_git_metadata(canonical_relative)?;
    ensure!(
        !crate::config::v2::discover::automatic_v2_config_paths(&canonical_root)
            .contains(&canonical_path)
            && crate::config::v2::discover::classify_fragment(&canonical_root, &canonical_path)
                .context("baselineRatchet destination must be outside config discovery")?
                .is_none()
            && crate::config::v2::discover::classify_fragment(root, path)
                .context("baselineRatchet destination must be outside config discovery")?
                .is_none(),
        "baselineRatchet destination must be outside config discovery"
    );
    Ok(())
}
