use super::AnalysisDiagnostics;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use crate::fx::{fx_map, FxHashMap};
use anyhow::{Context, Result};
use std::collections::hash_map::Entry;
use std::path::{Path, PathBuf};

type Entries = FxHashMap<String, Vec<(String, Option<String>)>>;

#[derive(Default)]
pub(crate) struct Baselines {
    files: FxHashMap<PathBuf, Entries>,
}

impl Baselines {
    pub(super) fn apply(
        &mut self,
        root: &Path,
        sources: Option<&SourceStore>,
        path: &str,
        application: &mut AnalysisDiagnostics,
    ) -> Result<()> {
        let path = normalize_path(&root.join(path));
        let by_file = match self.files.entry(path) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let sources = sources
                    .context("test correspondence baseline requires the prepared source store")?;
                let by_file = read(sources, entry.key())?;
                entry.insert(by_file)
            }
        };
        for findings in [&mut application.findings, &mut application.advisories] {
            findings.retain(|finding| {
                let Some(entries) = by_file.get_mut(&finding.file) else {
                    return true;
                };
                let matched = entries.iter().position(|(message, target)| {
                    message == &finding.message && target == &finding.target
                });
                if let Some(index) = matched {
                    entries.swap_remove(index);
                }
                matched.is_none()
            });
        }
        Ok(())
    }
}

fn read(sources: &SourceStore, path: &Path) -> Result<Entries> {
    let source = sources
        .read_path(path)
        .with_context(|| format!("read test correspondence baseline {}", path.display()))?;
    let recorded: Vec<(String, String, Option<String>)> = serde_json::from_str(&source)
        .with_context(|| format!("parse test correspondence baseline {}", path.display()))?;
    let mut by_file = fx_map();
    for (file, message, target) in recorded {
        by_file
            .entry(file)
            .or_insert_with(Vec::new)
            .push((message, target));
    }
    Ok(by_file)
}
