use super::super::changed_lines::ChangedLines;
use crate::codebase::ts_source::SourceStore;
use anyhow::Result;
use no_mistakes_metrics::FunctionComplexity;
use no_mistakes_rules_quality::crap::CrapScope;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) enum Selection {
    Project,
    Files(BTreeSet<PathBuf>),
    Diff(BTreeMap<String, ChangedLines>),
}

fn changed_lines(
    sources: &SourceStore,
    root: &Path,
    base: &str,
    paths: &[PathBuf],
) -> Result<BTreeMap<String, ChangedLines>> {
    super::super::changed_lines::changed_lines_shared(sources, root, base, paths, "CRAP")
}

impl Selection {
    pub(super) fn prepare(
        sources: &SourceStore,
        root: &Path,
        scope: &CrapScope,
        paths: &[PathBuf],
    ) -> Result<Self> {
        Ok(match scope {
            CrapScope::Project => Self::Project,
            CrapScope::File { paths } => Self::Files(paths.iter().map(PathBuf::from).collect()),
            CrapScope::Diff { base } => Self::Diff(changed_lines(sources, root, base, paths)?),
        })
    }

    pub(super) fn includes_file(&self, path: &str) -> bool {
        match self {
            Self::Project => true,
            Self::Files(paths) => paths.contains(Path::new(path)),
            Self::Diff(lines) => lines.contains_key(path),
        }
    }

    pub(super) fn unmatched_files(&self, root: &Path, files: &[PathBuf]) -> Vec<PathBuf> {
        let Self::Files(requested) = self else {
            return Vec::new();
        };
        let matched = files
            .iter()
            .map(|path| PathBuf::from(crate::codebase::ts_source::relative_slash_path(root, path)))
            .collect::<BTreeSet<_>>();
        requested.difference(&matched).cloned().collect()
    }

    pub(super) fn includes(&self, function: &FunctionComplexity) -> bool {
        self.includes_span(&function.file, function.start_line, function.end_line)
    }

    pub(super) fn includes_diagnostic(
        &self,
        root: &Path,
        sources: &crate::codebase::ts_source::SourceStore,
        finding: &no_mistakes_rule_kernel::finding::RuleFinding,
    ) -> bool {
        if !matches!(self, Self::Diff(_)) {
            return true;
        }
        let path = root.join(&finding.file);
        if path.extension().and_then(std::ffi::OsStr::to_str) != Some("rs") {
            return true;
        }
        let Ok(source) = sources.read_path(&path) else {
            return true;
        };
        let Ok(report) = sources.rust_complexity(&path, &source, &finding.file) else {
            return true;
        };
        let mut owners = report
            .opaque_macro_owners
            .into_iter()
            .filter(|(line, _)| *line == finding.line)
            .peekable();
        owners.peek().is_none()
            || owners.any(|(_, owner)| {
                owner.is_none_or(|(start, end)| self.includes_span(&finding.file, start, end))
            })
    }

    fn includes_span(&self, file: &str, start: u32, end: u32) -> bool {
        match self {
            Self::Diff(lines) => lines.get(file).is_some_and(|lines| {
                lines.added.range(start..=end).next().is_some()
                    || lines.deletion_anchors.range(start..end).next().is_some()
            }),
            _ => true,
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
