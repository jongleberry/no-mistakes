//! What the callers of `react analyze` and `react check` print.

use super::types::{ComponentFacts, Reported, Violation};

use no_mistakes_ts_facts::unread::IncompleteFile;
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyzeReport<'a> {
    components: &'a [ComponentFacts],
    incomplete_files: &'a [IncompleteFile],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckReport<'a> {
    findings: &'a [Violation],
    incomplete_files: &'a [IncompleteFile],
}

fn warn_incomplete_files(files: &[IncompleteFile], consequence: &str) {
    for file in files {
        if file.reason == "missing-facts" {
            crate::diagnostics::print_stderr(format_args!("warning: {}", file.line()));
        } else {
            crate::cli::warn_incomplete_files(std::slice::from_ref(file), consequence);
        }
    }
}

impl Reported<ComponentFacts> {
    pub fn report(&self) -> AnalyzeReport<'_> {
        AnalyzeReport {
            components: &self.items,
            incomplete_files: &self.incomplete_files,
        }
    }

    /// The components alone cannot name every unread file, so stderr does.
    pub fn components(&self) -> &[ComponentFacts] {
        let consequence = "its components, and what others inherit from them, are missing";
        warn_incomplete_files(&self.incomplete_files, consequence);
        &self.items
    }
}

impl Reported<Violation> {
    pub fn report(&self) -> CheckReport<'_> {
        CheckReport {
            findings: &self.items,
            incomplete_files: &self.incomplete_files,
        }
    }

    /// The findings alone cannot name any unread file, so stderr does.
    pub fn findings(&self) -> &[Violation] {
        let consequence = "its components were not checked, nor what others inherit from them";
        warn_incomplete_files(&self.incomplete_files, consequence);
        &self.items
    }

    /// Fails when a target is not judged: a caller that sees only the findings
    /// would take an empty list for a pass.
    pub fn judged(&self) -> anyhow::Result<&[Violation]> {
        if self.unjudged_files.is_empty() {
            return Ok(self.findings());
        }
        let files: Vec<_> = self
            .incomplete_files
            .iter()
            .filter(|unread| self.unjudged_files.contains(&unread.file))
            .map(IncompleteFile::line)
            .collect();
        if self
            .incomplete_files
            .iter()
            .any(|file| file.reason == "missing-facts")
        {
            anyhow::bail!("react check could not judge every target. Use `includeDiagnostics: true` for details.\n{}", files.join("\n"));
        }
        anyhow::bail!(
            "react check could not judge every target, because it could not read these files. Fix each file, or set `includeDiagnostics: true` to get the findings of the others with `incompleteFiles`:\n{}",
            files.join("\n")
        )
    }
}
