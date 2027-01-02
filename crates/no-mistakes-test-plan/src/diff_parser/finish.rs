use super::stream::PendingDiffFile;
use super::{strip_ab_prefix, DiffFile, DiffFileStatus};
use std::path::{Path, PathBuf};

impl PendingDiffFile {
    pub(super) fn finish(mut self) -> DiffFile {
        if let Some(hunk) = self.current_hunk.take() {
            self.hunks.push(hunk);
        }

        if let (Some(from), Some(to)) = (self.rename_from, self.rename_to) {
            return DiffFile {
                path: to,
                status: DiffFileStatus::Renamed,
                old_path: Some(from),
                content_unchanged: !self.content_edit,
                empty_preimage: self.empty_preimage,
                removed_lines: self.removed_lines,
                added_lines: self.added_lines,
                context_lines: self.context_lines,
                hunk_lines: self.hunk_lines,
                hunks: self.hunks,
            };
        }

        if let (Some(from), Some(to)) = (self.copy_from, self.copy_to) {
            return DiffFile {
                path: to,
                status: DiffFileStatus::Copied,
                old_path: Some(from),
                content_unchanged: !self.content_edit,
                empty_preimage: self.empty_preimage,
                removed_lines: self.removed_lines,
                added_lines: self.added_lines,
                context_lines: self.context_lines,
                hunk_lines: self.hunk_lines,
                hunks: self.hunks,
            };
        }

        let status = match (self.minus_path.as_deref(), self.plus_path.as_deref()) {
            (Some(path), _) if path == Path::new("/dev/null") => DiffFileStatus::Added,
            (_, Some(path)) if path == Path::new("/dev/null") => DiffFileStatus::Deleted,
            // A hunkless deletion/addition (an empty or binary file) has no
            // `--- `/`+++ ` lines at all — git relies on the mode-change
            // header lines instead, so they're the only signal left.
            (None, None) if self.deleted_file_mode => DiffFileStatus::Deleted,
            (None, None) if self.new_file_mode => DiffFileStatus::Added,
            _ => DiffFileStatus::Modified,
        };

        // Prefer the unambiguous `---`/`+++` path over the header-derived
        // `old_path`/`new_path`: `diff --git a/X b/Y` is split on the first
        // literal " b/", which misparses a path that itself contains that
        // substring (e.g. `a b/file.ts`), while a `--- `/`+++ ` line is a
        // single path with no such split needed. Fall back to the header
        // only when there is no hunk at all to read a path from.
        let path = match status {
            DiffFileStatus::Deleted => self
                .minus_path
                .as_deref()
                .filter(|path| *path != Path::new("/dev/null"))
                .map(strip_ab_prefix)
                .unwrap_or_else(|| self.old_path.unwrap_or(self.new_path)),
            DiffFileStatus::Added
            | DiffFileStatus::Modified
            | DiffFileStatus::Renamed
            | DiffFileStatus::Copied => self
                .plus_path
                .as_deref()
                .filter(|path| *path != Path::new("/dev/null"))
                .map(strip_ab_prefix)
                .unwrap_or(self.new_path),
        };

        DiffFile {
            path,
            status,
            old_path: None,
            content_unchanged: self.old_mode && self.new_mode && !self.content_edit,
            empty_preimage: self.empty_preimage,
            removed_lines: self.removed_lines,
            added_lines: self.added_lines,
            context_lines: self.context_lines,
            hunk_lines: self.hunk_lines,
            hunks: self.hunks,
        }
    }
}

pub(super) fn dedup_diff_files(files: Vec<DiffFile>) -> Vec<DiffFile> {
    let mut index: std::collections::HashMap<PathBuf, usize> = std::collections::HashMap::new();
    let mut out: Vec<DiffFile> = Vec::new();
    for f in files {
        if let Some(&i) = index.get(&f.path) {
            out[i].empty_preimage &= f.empty_preimage;
            out[i].content_unchanged &= f.content_unchanged;
            out[i].removed_lines.extend(f.removed_lines);
            out[i].added_lines.extend(f.added_lines);
            out[i].context_lines.extend(f.context_lines);
            out[i].hunk_lines.extend(f.hunk_lines);
            out[i].hunks.extend(f.hunks);
        } else {
            index.insert(f.path.clone(), out.len());
            out.push(f);
        }
    }
    out
}
