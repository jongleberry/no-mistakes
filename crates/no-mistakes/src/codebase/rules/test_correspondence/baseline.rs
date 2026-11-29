use super::RuleFinding;
use crate::codebase::ts_source::SourceStore;
use crate::fx::fx_map;
use anyhow::{Context, Result};
use std::path::Path;

pub(super) fn apply(
    root: &Path,
    sources: &SourceStore,
    path: &str,
    findings: &mut Vec<RuleFinding>,
) -> Result<()> {
    let path = root.join(path);
    let source = sources
        .read_path(&path)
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
    findings.retain(|finding| {
        let Some(entries) = by_file.get_mut(&finding.file) else {
            return true;
        };
        let matched = entries
            .iter()
            .position(|(message, target)| message == &finding.message && target == &finding.target);
        if let Some(index) = matched {
            entries.swap_remove(index);
        }
        matched.is_none()
    });
    Ok(())
}
