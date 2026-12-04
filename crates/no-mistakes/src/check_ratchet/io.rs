mod coverage;

use super::{BaselineCoverage, BaselineDocument, BaselineReport, BaselineSite, VERSION};
use crate::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use anyhow::{ensure, Context, Result};
use no_mistakes_rule_kernel::baseline::relative_baseline_path;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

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
        let path = root.join(&relative);
        crate::baseline_file_io::ensure_outside_git_metadata(&relative)?;
        ensure!(
            !crate::config::v2::discover::automatic_v2_config_paths(root).contains(&path)
                && crate::config::v2::discover::classify_fragment(root, &path)
                    .context("baselineRatchet destination must be outside config discovery")?
                    .is_none(),
            "baselineRatchet destination must be outside config discovery"
        );
        let context = || format!("read check baseline `{file}`");
        let baseline = match crate::baseline_file_io::check_path(root, &path)? {
            true => {
                let raw = sources.read_path(&path).with_context(context)?;
                let baseline: BaselineDocument =
                    serde_json::from_str(&raw).with_context(context)?;
                validate(&baseline).with_context(context)?;
                Some(baseline)
            }
            false => {
                ensure!(
                    write,
                    "check baseline `{file}` is missing; run no-mistakes check --write-baseline"
                );
                ensure!(
                    !visible.git_index_paths_for(root).contains(&path)
                        && !(visible.git_index_available_for(root)
                            && crate::baseline_file_io::staged_deletion(
                                root,
                                &relative.to_string_lossy().replace('\\', "/"),
                            )?),
                    "restore the tracked check baseline before rewriting it"
                );
                None
            }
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
                matches!(coverage, BaselineCoverage::Complete { .. }),
                "cannot write the check baseline without enabled checks and a complete report"
            );
            let doc = report.document(!existing, unchecked);
            validate(&doc)?;
            crate::baseline_file_io::publish(&self.root, &self.file, &doc, existing)?;
            if !existing {
                let current = std::mem::take(&mut report.new);
                report = BaselineReport::compare(
                    self.file,
                    doc.entries,
                    current.into_iter().chain(report.exempted).collect(),
                    &coverage,
                )
                .0;
            }
            for entry in report.stale.drain(..) {
                report
                    .counts
                    .get_mut(&entry.kind)
                    .expect("stale kind was counted")
                    .stale = 0;
            }
            report
                .counts
                .retain(|_, counts| counts.new + counts.baselined + counts.exempted > 0);
            report.baseline_updated = true;
        }
        Ok(report)
    }
}

pub(super) fn validate(doc: &BaselineDocument) -> Result<()> {
    ensure!(
        doc.version == VERSION,
        "unsupported check baseline version {}",
        doc.version
    );
    let mut keys = BTreeSet::new();
    for entry in &doc.entries {
        let normalized = relative_baseline_path("baselineRatchet", "entry file", &entry.file)?;
        ensure!(
            normalized.to_string_lossy().replace('\\', "/") == entry.file,
            "check baseline entry file must be normalized"
        );
        ensure!(
            matches!(entry.kind.as_str(), "unanalyzable" | "unproven-query")
                || entry
                    .kind
                    .strip_prefix("advisory:")
                    .is_some_and(|rule| !rule.trim().is_empty()),
            "unknown check baseline kind `{}`",
            entry.kind
        );
        ensure!(
            entry.fingerprint.len() == 32
                && entry
                    .fingerprint
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase()),
            "invalid check baseline fingerprint for `{}`",
            entry.file
        );
        ensure!(
            entry.count > 0,
            "check baseline count must be positive for `{}`",
            entry.file
        );
        ensure!(
            keys.insert((
                &entry.kind,
                &entry.file,
                &entry.fingerprint,
                &entry.analysis_profiles,
            )),
            "duplicate check baseline entry for `{}`",
            entry.file
        );
    }
    Ok(())
}
