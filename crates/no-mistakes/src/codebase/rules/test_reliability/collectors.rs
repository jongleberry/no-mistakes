use crate::codebase::ts_source::SourceStore;
use anyhow::Result;
use no_mistakes_rules_testing::test_reliability::{native, workflow, Location};
use std::path::Path;

pub(super) fn collect_workflow(
    path: &Path,
    sources: &SourceStore,
    commands: &[Vec<String>],
) -> Result<Vec<Location>> {
    let document = sources.parse_yaml_path(path)?;
    let source = sources.read_path(path)?;
    Ok(workflow::collect_from_parsed(&document, &source, commands))
}

pub(super) fn collect_native(
    path: &Path,
    sources: &SourceStore,
) -> std::result::Result<Vec<Location>, String> {
    let source = sources.read_path(path).map_err(|err| err.to_string())?;
    native::collect(path, &source)
}
