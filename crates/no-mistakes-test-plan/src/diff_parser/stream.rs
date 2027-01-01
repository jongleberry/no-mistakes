use super::{dedup_diff_files, parse_diff_header, parse_git_path, parse_hunk_header};
use super::{DiffFile, DiffHunk, HunkLineKind};
use anyhow::Result;
use std::path::PathBuf;

/// Shared line parser for streamed Git output and caller-supplied patches.
pub(crate) struct DiffStreamParser {
    results: Vec<DiffFile>,
    current: Option<PendingDiffFile>,
    path_error: Option<String>,
}

/// Each Git block owns its paths because the caller can reuse the line buffer.
#[derive(Default)]
pub(super) struct PendingDiffFile {
    pub(super) old_mode: bool,
    pub(super) new_mode: bool,
    pub(super) content_edit: bool,
    pub(super) old_path: Option<PathBuf>,
    pub(super) new_path: PathBuf,
    pub(super) rename_from: Option<PathBuf>,
    pub(super) rename_to: Option<PathBuf>,
    pub(super) copy_from: Option<PathBuf>,
    pub(super) copy_to: Option<PathBuf>,
    pub(super) minus_path: Option<PathBuf>,
    pub(super) plus_path: Option<PathBuf>,
    /// Set on a header-phase `deleted file mode` line. Git omits `--- `/
    /// `+++ ` entirely for a hunkless deletion (an empty or binary file), so
    /// this is the only signal available for those cases.
    pub(super) deleted_file_mode: bool,
    pub(super) empty_preimage: bool,
    /// Set on a header-phase `new file mode` line, the additive counterpart
    /// to `deleted_file_mode` (distinct from a pure `new mode` line, which
    /// marks a mode-only change on an existing file).
    pub(super) new_file_mode: bool,
    pub(super) removed_lines: Vec<String>,
    pub(super) added_lines: Vec<String>,
    pub(super) context_lines: Vec<String>,
    pub(super) hunk_lines: Vec<(HunkLineKind, String)>,
    pub(super) hunks: Vec<DiffHunk>,
    pub(super) current_hunk: Option<DiffHunk>,
    in_hunk: bool,
    path_error: Option<String>,
}

impl DiffStreamParser {
    pub(crate) fn new() -> Self {
        Self {
            results: Vec::new(),
            current: None,
            path_error: None,
        }
    }

    /// Feed one line of unified-diff text (without its trailing newline, same
    /// convention as `str::lines()`).
    pub(crate) fn push_line(&mut self, line: &str) {
        if line.starts_with("diff --git ") {
            self.finalize_current();
            match parse_diff_header(line) {
                Ok((old_path, new_path)) => {
                    self.current = Some(PendingDiffFile::new(old_path, new_path));
                }
                Err(error) => self.path_error = Some(error.to_string()),
            }
            return;
        }
        if let Some(pending) = self.current.as_mut() {
            pending.push_line(line);
        }
    }

    fn finalize_current(&mut self) {
        if let Some(pending) = self.current.take() {
            if let Some(error) = pending.path_error.clone() {
                self.path_error.get_or_insert(error);
            } else {
                self.results.push(pending.finish());
            }
        }
    }

    /// Finalize any in-progress block and return the parsed, deduplicated
    /// diff files.
    pub(crate) fn finish_checked(mut self) -> Result<Vec<DiffFile>> {
        self.finalize_current();
        if let Some(error) = self.path_error {
            anyhow::bail!("{error}")
        }
        Ok(dedup_diff_files(self.results))
    }
}

impl PendingDiffFile {
    fn new(old_path: Option<PathBuf>, new_path: PathBuf) -> Self {
        Self {
            old_path,
            new_path,
            ..Self::default()
        }
    }

    fn push_line(&mut self, line: &str) {
        // Once inside a hunk, payload lines whose body happens to start
        // with `--- ` or `+++ ` (e.g. an actual `--- foo` line in the file
        // content) must NOT be re-classified as path headers, or we'd
        // overwrite the captured paths and drop the line from
        // removed/added accumulation.
        if self.in_hunk {
            if let Some(rest) = line.strip_prefix('-') {
                self.removed_lines.push(rest.to_string());
                self.hunk_lines
                    .push((HunkLineKind::Removed, rest.to_string()));
                if let Some(hunk) = self.current_hunk.as_mut() {
                    hunk.lines.push((HunkLineKind::Removed, rest.to_string()));
                }
            } else if let Some(rest) = line.strip_prefix('+') {
                self.added_lines.push(rest.to_string());
                self.hunk_lines
                    .push((HunkLineKind::Added, rest.to_string()));
                if let Some(hunk) = self.current_hunk.as_mut() {
                    hunk.lines.push((HunkLineKind::Added, rest.to_string()));
                }
            } else if let Some(rest) = line.strip_prefix(' ') {
                self.context_lines.push(rest.to_string());
                self.hunk_lines
                    .push((HunkLineKind::Context, rest.to_string()));
                if let Some(hunk) = self.current_hunk.as_mut() {
                    hunk.lines.push((HunkLineKind::Context, rest.to_string()));
                }
            } else if line.starts_with("@@") {
                if let Some(hunk) = self.current_hunk.take() {
                    self.hunks.push(hunk);
                }
                self.current_hunk = parse_hunk_header(line);
            }
            return;
        }
        // A binary or truncated patch can change content without a single hunk.
        if line.starts_with("old mode ") {
            self.old_mode = true;
        } else if line.starts_with("new mode ") {
            self.new_mode = true;
        } else if line.starts_with("Binary files ")
            || line == "GIT binary patch"
            || (line.starts_with("similarity index ") && line != "similarity index 100%")
        {
            self.content_edit = true;
        } else if let Some(rest) = line.strip_prefix("rename from ") {
            self.assign_path(rest, |pending, path| pending.rename_from = Some(path));
        } else if let Some(rest) = line.strip_prefix("rename to ") {
            self.assign_path(rest, |pending, path| pending.rename_to = Some(path));
        } else if let Some(rest) = line.strip_prefix("copy from ") {
            self.assign_path(rest, |pending, path| pending.copy_from = Some(path));
        } else if let Some(rest) = line.strip_prefix("copy to ") {
            self.assign_path(rest, |pending, path| pending.copy_to = Some(path));
        } else if let Some(rest) = line.strip_prefix("--- ") {
            self.assign_path(rest, |pending, path| pending.minus_path = Some(path));
        } else if let Some(rest) = line.strip_prefix("+++ ") {
            self.assign_path(rest, |pending, path| pending.plus_path = Some(path));
        } else if let Some(index) = line.strip_prefix("index ") {
            self.content_edit = true;
            self.empty_preimage = index.split_once("..").is_some_and(|(old, _)| {
                // Git may abbreviate the SHA-1 or SHA-256 object name.
                old.len() >= 7
                    && [
                        "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391",
                        "473a0f4c3be8a93681a267e3b1e9a7dcda1185436fe141f7749120a303721813",
                    ]
                    .iter()
                    .any(|empty| empty.starts_with(old))
            });
        } else if line.starts_with("deleted file mode") {
            self.deleted_file_mode = true;
        } else if line.starts_with("new file mode") {
            self.new_file_mode = true;
        } else if line.starts_with("@@") {
            self.content_edit = true;
            self.in_hunk = true;
            self.current_hunk = parse_hunk_header(line);
        }
    }

    fn assign_path(&mut self, raw: &str, assign: impl FnOnce(&mut Self, PathBuf)) {
        match parse_git_path(raw) {
            Ok(path) => assign(self, path),
            Err(error) => self.path_error = Some(error.to_string()),
        }
    }
}
