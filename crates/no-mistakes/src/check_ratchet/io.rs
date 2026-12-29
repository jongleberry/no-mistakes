mod coverage;
mod lines;

use super::{BaselineCoverage, BaselineDocument, BaselineReport, BaselineSite, BaselineWriteMode};
use crate::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use anyhow::{ensure, Context, Result};
use no_mistakes_rule_kernel::baseline::relative_baseline_path;
use no_mistakes_rule_kernel::check_ratchet::{validate, Coverage};
use std::path::{Path, PathBuf};

pub struct BaselineRun {
    root: PathBuf,
    file: String,
    baseline: Option<BaselineDocument>,
    original: Option<std::sync::Arc<str>>,
    mode: BaselineWriteMode,
}

impl BaselineRun {
    pub(crate) fn document(&self) -> Option<&BaselineDocument> {
        self.baseline.as_ref()
    }

    pub fn load(
        root: &Path,
        sources: &SourceStore,
        visible: &VisiblePathSnapshot,
        file: Option<&str>,
        mode: BaselineWriteMode,
    ) -> Result<Option<Self>> {
        let Some(file) = file else {
            ensure!(
                !mode.writes(),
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
        let (baseline, original) = if exists {
            let raw = sources.read_path(&path).with_context(context)?;
            let baseline = lines::parse(file, &raw).with_context(context)?;
            validate(&baseline).with_context(context)?;
            (Some(baseline), Some(raw))
        } else {
            ensure!(
                mode.writes(),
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
            (None, None)
        };
        Ok(Some(Self {
            root: root.to_path_buf(),
            file: file.to_owned(),
            baseline,
            original,
            mode,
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
        let transfer = matches!(self.mode, BaselineWriteMode::Transfer(_));
        let mut previous = if existing && (self.mode.allows_growth() || transfer) {
            baseline.clone()
        } else {
            Vec::new()
        };
        let (mut report, unchecked) =
            BaselineReport::compare(self.file.clone(), baseline, sites, &coverage);
        if !self.mode.writes() || transfer {
            report.find_complexity_moves();
        }
        if self.mode.writes() {
            ensure!(
                coverage.is_complete(),
                "cannot write the check baseline without enabled checks and a complete report"
            );
            let include_new = !existing || self.mode.allows_growth();
            let doc = if let BaselineWriteMode::Transfer(id) = self.mode {
                report.transfer(id, &mut previous)?;
                let sites = report
                    .new
                    .into_iter()
                    .chain(report.baselined)
                    .chain(report.exempted)
                    .collect();
                report =
                    BaselineReport::compare(self.file.clone(), previous.clone(), sites, &coverage)
                        .0;
                report.find_complexity_moves();
                BaselineDocument {
                    version: 1,
                    entries: std::mem::take(&mut previous),
                }
            } else {
                report.document(include_new, unchecked)
            };
            validate(&doc)?;
            let relative = relative_baseline_path("baselineRatchet", "file", &self.file)?;
            let path = crate::config::resolve(&self.root, &relative);
            ensure_allowed_destination(&self.root, &path)?;
            let written = lines::publish(&self.root, &self.file, &doc, existing)?;
            report = if transfer {
                report
            } else if !existing {
                report.mark_initial_write(doc.entries, &coverage)
            } else if self.mode.allows_growth() {
                report.mark_growth_written(&previous, doc.entries, &coverage)
            } else {
                report.mark_refresh_written()
            };
            report.baseline_updated = self.original.as_deref().map(str::as_bytes) != Some(&written);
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
