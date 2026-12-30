use super::{PlanArgs, PlanFormat};
use std::path::{Path, PathBuf};

const LIMIT: usize = 5;

/// Remember the active runner even when multiple plans share a prepared request.
#[derive(Clone, Copy, Default)]
pub(super) enum WarningFiles {
    #[default]
    Preview,
    Framework(super::TestFramework),
    All,
}

impl PlanArgs {
    pub(super) fn warning_files(&self) -> WarningFiles {
        if self.full_warning_files || (!self.json && self.format == Some(PlanFormat::Explain)) {
            WarningFiles::All
        } else {
            self.framework
                .map_or(WarningFiles::Preview, WarningFiles::Framework)
        }
    }
}

impl WarningFiles {
    pub(super) fn paths<'a>(self, root: &Path, paths: impl Iterator<Item = &'a PathBuf>) -> String {
        let mut files: Vec<_> = paths
            .map(|path| {
                let file = super::plan::relative_path(root, path);
                if file.is_empty() {
                    ".".to_owned()
                } else {
                    file
                }
            })
            .collect();
        files.sort_unstable();
        self.quoted(files.iter())
    }

    /// Importer lists and MSBuild sets already iterate in relative path order.
    pub(super) fn quoted<'a>(self, files: impl ExactSizeIterator<Item = &'a String>) -> String {
        self.render(files.map(|file| format!("`{file}`")), ", ")
    }

    pub(super) fn plain(self, files: &[String]) -> String {
        let mut sorted: Vec<_> = files.iter().collect();
        sorted.sort_unstable();
        self.render(sorted.into_iter().cloned(), ", ")
    }

    pub(super) fn render(
        self,
        files: impl ExactSizeIterator<Item = String>,
        separator: &str,
    ) -> String {
        let count = files.len();
        if matches!(self, Self::All) || count <= LIMIT {
            return files.collect::<Vec<_>>().join(separator);
        }
        let shown = files.take(LIMIT).collect::<Vec<_>>().join(separator);
        let remaining = count - LIMIT;
        let runner = match self {
            Self::Framework(framework) => format!(
                " {}",
                super::configured_plan::environment::framework_name(framework)
            ),
            _ => String::new(),
        };
        format!("{shown} and {remaining} more (see all {count} with `no-mistakes tests plan{runner} --format explain` using the same inputs)")
    }
}

impl super::TestPlan {
    pub(in crate::tests) fn unaccounted_warning(&self, files: WarningFiles) -> Option<String> {
        (!self.unaccounted_changed_files.is_empty()).then(|| {
            format!(
                "No selected test or reason accounted for these changed files: {}",
                files.plain(&self.unaccounted_changed_files)
            )
        })
    }
}
