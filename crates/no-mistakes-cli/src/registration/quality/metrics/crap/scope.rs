use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::rules::changed_lines::{
    changed_lines_cached, ChangedLines, ChangedLinesSpec,
};
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_metrics::FunctionComplexity;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::crap::CrapScope;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) enum Selection {
    Project,
    Files(BTreeMap<PathBuf, usize>),
    Diff(Arc<BTreeMap<String, ChangedLines>>),
}

impl Selection {
    pub(crate) fn prepare(
        root: &Path,
        scope: &CrapScope,
        paths: &[PathBuf],
        session: Option<&AnalysisSession>,
    ) -> Result<Self> {
        Ok(match scope {
            CrapScope::Project => Self::Project,
            CrapScope::File { paths } => {
                let mut requested = BTreeMap::new();
                for (index, path) in paths.iter().enumerate() {
                    requested.entry(PathBuf::from(path)).or_insert(index);
                }
                Self::Files(requested)
            }
            CrapScope::Diff { base } => Self::Diff(changed_lines_cached(
                session,
                root,
                ChangedLinesSpec::worktree(base),
                paths,
                "CRAP",
            )?),
        })
    }

    pub(crate) fn includes_file(&self, path: &str) -> bool {
        match self {
            Self::Project => true,
            Self::Files(paths) => paths.contains_key(Path::new(path)),
            Self::Diff(lines) => lines.contains_key(path),
        }
    }

    pub(super) fn unmatched_files(&self, root: &Path, files: &[PathBuf]) -> Vec<(&Path, usize)> {
        let Self::Files(requested) = self else {
            return Vec::new();
        };
        let matched = files
            .iter()
            .map(|path| PathBuf::from(relative_slash_path(root, path)))
            .collect::<BTreeSet<_>>();
        requested
            .iter()
            .filter(|(path, _)| !matched.contains(*path))
            .map(|(path, index)| (path.as_path(), *index))
            .collect()
    }

    pub(crate) fn includes(&self, function: &FunctionComplexity) -> bool {
        self.includes_span(&function.file, function.start_line, function.end_line)
    }

    pub(super) fn includes_diagnostic(
        &self,
        root: &Path,
        sources: &SourceStore,
        finding: &RuleFinding,
    ) -> bool {
        if !matches!(self, Self::Diff(_)) {
            return true;
        }
        let path = no_mistakes_core::config::resolve(root, Path::new(&finding.file));
        if path.extension().and_then(std::ffi::OsStr::to_str) != Some("rs") {
            return true;
        }
        // Returning true keeps the diagnostic; `collect_inputs` already reports read errors.
        // ast-grep-ignore: no-discarded-source-read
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
