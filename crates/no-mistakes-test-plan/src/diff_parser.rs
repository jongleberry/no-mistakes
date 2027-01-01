use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

mod finish;
mod paths;
mod preamble;
mod stream;

use finish::dedup_diff_files;
use paths::{parse_diff_header, parse_git_path, parse_hunk_header, strip_ab_prefix};
pub(crate) use stream::DiffStreamParser;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffFileStatus {
    Added,
    Modified,
    Deleted,
    Renamed,
    Copied,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HunkLineKind {
    Removed,
    Added,
    Context,
}

/// One positioned unified-diff hunk. Keeping the ranges lets consumers
/// reconstruct a complete before/after file from the on-disk side without
/// guessing where repeated hunk text belongs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffHunk {
    pub old_start: usize,
    pub old_count: usize,
    pub new_start: usize,
    pub new_count: usize,
    pub lines: Vec<(HunkLineKind, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffFile {
    pub path: PathBuf,
    pub status: DiffFileStatus,
    /// The index header identifies a known empty blob even if Git omitted hunks.
    pub empty_preimage: bool,
    /// A mode-only change or a rename/copy without evidence of content edits.
    pub content_unchanged: bool,
    pub old_path: Option<PathBuf>,
    pub removed_lines: Vec<String>,
    pub added_lines: Vec<String>,
    /// Hunk context lines (those that begin with a space inside a `@@` body).
    /// Used by the diff-aware coverage hint scanners so a multi-line call like
    /// `router.push(\n  "/old"\n);` matches when the literal is on a `-` line
    /// but the `router.push(` token is only on context.
    pub context_lines: Vec<String>,
    /// All hunk lines in source order, tagged by kind. Preserves the relative
    /// position of `-`, `+`, and ` ` lines so multi-line regex scans can see
    /// the literal in the same surrounding shape it had in the file (e.g. a
    /// `router.push(` on a context line *before* a removed `"/old"`), which
    /// the per-kind vectors above can't reconstruct on their own.
    pub hunk_lines: Vec<(HunkLineKind, String)>,
    /// Positioned hunks in source order. Unlike `hunk_lines`, this preserves
    /// the exact coordinates needed to apply the patch in either direction.
    pub hunks: Vec<DiffHunk>,
}

impl DiffFile {
    /// Iterate hunk lines that survive in the post-diff state plus the
    /// removed lines, preserving source order. Used by the multi-line scan
    /// so a removed literal can match against the surrounding call shape
    /// that lives on context lines around it.
    pub fn removed_with_context_in_order(&self) -> Vec<String> {
        self.hunk_lines
            .iter()
            .filter(|(kind, _)| matches!(kind, HunkLineKind::Removed | HunkLineKind::Context))
            .map(|(_, text)| text.clone())
            .collect()
    }

    /// Symmetric view used to check whether a value extracted from the
    /// "removed ∪ context" buffer still appears on the post-diff side
    /// (added ∪ context, in source order).
    pub fn added_with_context_in_order(&self) -> Vec<String> {
        self.hunk_lines
            .iter()
            .filter(|(kind, _)| matches!(kind, HunkLineKind::Added | HunkLineKind::Context))
            .map(|(_, text)| text.clone())
            .collect()
    }
}

pub(crate) fn parse_unified_diff_checked(diff_text: &str) -> Result<Vec<DiffFile>> {
    let mut parser = DiffStreamParser::new();
    let mut preamble = Vec::new();
    let mut saw_git_header = false;
    for line in diff_text.lines() {
        if !saw_git_header && line.starts_with("diff --git ") {
            saw_git_header = true;
            preamble::validate_preamble(&preamble)?;
        } else if !saw_git_header {
            preamble.push(line);
        } else if preamble::is_combined_diff_header(line) {
            anyhow::bail!(preamble::MISSING_HEADER);
        }
        parser.push_line(line);
    }
    let files = parser
        .finish_checked()
        .context("provided unified diff contains a malformed path")?;
    if files.is_empty() && !diff_text.trim().is_empty() {
        anyhow::bail!(preamble::MISSING_HEADER);
    }
    Ok(files)
}

pub(crate) fn run_diff_command(command: &str, root: &Path) -> Result<String> {
    let mut child_command = std::process::Command::new("sh");
    child_command.args(["-c", command]).current_dir(root);
    let output = no_mistakes_invocation::command_output(&mut child_command)
        .with_context(|| format!("failed to run diff command: {command}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("diff command failed: {stderr}");
    }
    Ok(String::from_utf8(output.stdout)?)
}

#[cfg(test)]
#[path = "diff_parser/tests.rs"]
mod tests;
