use super::super::{allow_audit::AllowAudit, RuleFinding};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) struct ExceptionAudit {
    pub(crate) audit: AllowAudit,
    selectors: Vec<String>,
    files: Vec<Vec<String>>,
    universe: Option<Arc<Vec<PathBuf>>>,
    checked: dashmap::DashSet<PathBuf>,
}

impl ExceptionAudit {
    pub(crate) fn new(
        root: &Path,
        config: &NoMistakesConfig,
        rule: &RuleDef,
        sources: &SourceStore,
        option: &str,
        selectors: &[String],
    ) -> Self {
        let audit = AllowAudit::new(root, config, rule, Some(sources), option, selectors.len());
        let universe =
            (!selectors.is_empty() && audit.reports_unused()).then(|| sources.inventory().paths());
        Self {
            audit,
            selectors: selectors.to_vec(),
            files: Vec::new(),
            universe,
            checked: dashmap::DashSet::new(),
        }
    }

    /// Entries that name files are also stale when one of those files is proven missing.
    pub(crate) fn new_files(
        root: &Path,
        config: &NoMistakesConfig,
        rule: &RuleDef,
        sources: &SourceStore,
        option: &str,
        entries: impl IntoIterator<Item = (String, Vec<String>)>,
    ) -> Self {
        let (selectors, files): (Vec<_>, Vec<_>) = entries.into_iter().unzip();
        let count = selectors.len();
        Self {
            audit: AllowAudit::new_files(root, config, rule, Some(sources), option, count),
            files,
            ..Self::new(root, config, rule, sources, option, &selectors)
        }
    }

    pub(crate) fn in_baseline(mut self, root: &Path, file: &str, sources: &SourceStore) -> Self {
        self.audit = self.audit.in_baseline(root, file, sources);
        self
    }

    pub(crate) fn checked(&self, path: &Path) {
        if self.universe.is_some() {
            self.checked
                .insert(crate::codebase::ts_resolver::normalize_path(path));
        }
    }

    pub(crate) fn finish_application(
        &self,
        root: &Path,
        config: &NoMistakesConfig,
        rule: &RuleDef,
        sources: &SourceStore,
        session: Option<&crate::codebase::analysis_session::AnalysisSession>,
        domain: impl Fn(&Path) -> bool,
    ) -> anyhow::Result<Vec<RuleFinding>> {
        let Some(session) = session else {
            return Ok(Vec::new());
        };
        self.finish_scoped(
            sources,
            || super::super::selected_files::coverage_scope(root, config, rule, sources),
            || session.visible_paths(root).git_index_paths_for(root),
            domain,
            |_, _| true,
        )
    }

    pub(crate) fn finish(
        &self,
        _sources: &SourceStore,
        domain: impl Fn(&Path) -> bool,
    ) -> Vec<RuleFinding> {
        let Some(universe) = &self.universe else {
            return Vec::new();
        };
        let mut matched = false;
        let complete = universe.iter().filter(|path| domain(path)).all(|path| {
            matched = true;
            self.checked.contains(path)
        });
        self.audit.finish(
            |_| complete && matched,
            |index| self.selectors[index].clone(),
        )
    }

    /// A narrow selector can be complete even when another selector spans unchecked files.
    pub(crate) fn finish_scoped<F: Fn(&Path) -> bool>(
        &self,
        sources: &SourceStore,
        coverage_scope: impl FnOnce() -> anyhow::Result<F>,
        index_paths: impl FnOnce() -> Arc<Vec<PathBuf>>,
        domain: impl Fn(&Path) -> bool,
        includes: impl Fn(usize, &Path) -> bool,
    ) -> anyhow::Result<Vec<RuleFinding>> {
        let Some(universe) = &self.universe else {
            return Ok(Vec::new());
        };
        // Index-only paths count against completeness without requesting their sources.
        let in_scope = coverage_scope()?;
        let indexed = index_paths();
        let omitted = indexed
            .iter()
            .filter(|path| sources.inventory().id_for_normalized_path(path).is_none());
        let candidates: Vec<_> = universe
            .iter()
            .chain(omitted)
            .filter(|path| domain(path) && in_scope(path))
            .collect();
        let files = |index: usize| self.files.get(index).map_or(&[][..], Vec::as_slice);
        Ok(self.audit.finish(
            |index| {
                if files(index)
                    .iter()
                    .any(|file| self.audit.is_deleted(file, &indexed))
                {
                    return true;
                }
                // Another application can share the baseline and own the other rows.
                if !self.audit.covers_baseline_row(files(index)) {
                    return false;
                }
                let mut matched = false;
                for path in &candidates {
                    if includes(index, path) {
                        matched = true;
                        if !self.checked.contains(*path) {
                            return false;
                        }
                    }
                }
                matched
            },
            |index| self.selectors[index].clone(),
        ))
    }
}

impl AllowAudit {
    fn is_deleted(&self, file: &str, git_index: &Arc<Vec<PathBuf>>) -> bool {
        self.missing
            .as_ref()
            .is_some_and(|scope| scope.is_deleted(file, || git_index.clone()))
    }

    fn covers_baseline_row(&self, files: &[String]) -> bool {
        !self.in_baseline
            || self
                .missing
                .as_ref()
                .is_some_and(|scope| files.iter().all(|file| scope.includes_file(file)))
    }
}
