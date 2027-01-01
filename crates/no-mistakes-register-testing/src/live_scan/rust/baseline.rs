use anyhow::{Context, Result};
use no_mistakes_core::codebase::rules::test_no_live_repository_scan::RULE_ID;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_rules_testing::test_no_live_repository_scan::rust::baseline::{parse, Baseline};
use std::path::Path;

pub(super) fn read(
    root: &Path,
    sources: &SourceStore,
    path: Option<&str>,
) -> Result<Option<Baseline>> {
    let Some(path) = path else {
        return Ok(None);
    };
    let resolved = normalize_path(&no_mistakes_core::config::resolve(root, Path::new(path)));
    let display = relative_slash_path(root, &resolved);
    let source = sources
        .read_path(&resolved)
        .with_context(|| format!("read {RULE_ID} baseline `{display}`"))?;
    parse(display, &source).map(Some)
}
