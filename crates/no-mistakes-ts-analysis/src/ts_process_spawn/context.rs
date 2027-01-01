//! The file being read, and the edges its launches resolve to.

use super::launch::Launch;
use super::resolve::{looks_like_file_path, resolve_entry_file};
use super::{LaunchGap, SpawnEdge};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};

pub(super) struct SpawnContext<'a> {
    pub(super) file_path: &'a Path,
    pub(super) source: &'a str,
    pub(super) root: &'a Path,
    pub(super) visible_files: Option<&'a dyn crate::ts_resolver::VisiblePathLookup>,
    pub(super) keep_probe: &'a dyn Fn(&Path) -> bool,
    pub(super) semantic: Option<&'a oxc_semantic::Semantic<'a>>,
    /// Where the launch being read starts.
    pub(super) at: Cell<u32>,
    pub(super) gaps: RefCell<Vec<LaunchGap>>,
}

impl SpawnContext<'_> {
    pub(super) fn resolve(&self, token: &str, cwd: Option<&str>) -> Option<PathBuf> {
        resolve_entry_file(
            token,
            cwd,
            self.file_path,
            self.root,
            self.visible_files,
            |_| {},
        )
    }

    /// Records resolved scripts and loaded files, plus failed probes
    /// accepted by `keep_probe` so their directory links remain traceable.
    /// `offset` is where the launching call starts.
    pub(super) fn push(
        &self,
        launch: Launch,
        cwd: Option<&str>,
        offset: Option<u32>,
        out: &mut Vec<SpawnEdge>,
    ) {
        if !launch.unreadable.is_empty() {
            self.record_gap(launch.unreadable);
        }
        // A bare loaded name, as in `--import tsx`, is a package.
        let loaded = launch.loaded.iter().filter(|m| looks_like_file_path(m));
        for token in launch.script.iter().chain(loaded) {
            let mut record = |entry| {
                out.push(SpawnEdge {
                    spawner: self.file_path.to_path_buf(),
                    entry,
                    offset,
                });
            };
            // Preserve failed linked probes without shadowing a root fallback.
            if let Some(entry) = resolve_entry_file(
                token,
                cwd,
                self.file_path,
                self.root,
                self.visible_files,
                |path| {
                    if (self.keep_probe)(path) {
                        record(path.to_owned());
                    }
                },
            ) {
                record(entry);
            }
        }
    }

    fn record_gap(&self, names: Vec<String>) {
        let before = &self.source.as_bytes()[..self.at.get() as usize];
        let line = before.iter().filter(|byte| **byte == b'\n').count() + 1;
        self.gaps.borrow_mut().push(LaunchGap {
            spawner: self.file_path.to_path_buf(),
            line: line as u32,
            names,
        });
    }
}
