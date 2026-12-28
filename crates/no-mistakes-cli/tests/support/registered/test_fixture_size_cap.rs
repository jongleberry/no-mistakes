use crate::codebase::rules::test_fixture_size_cap::*;
use crate::codebase::ts_source::SourceStore;
use std::path::PathBuf;

fn source_store_for_files(files: &[PathBuf]) -> std::sync::Arc<SourceStore> {
    crate::codebase::rules::source_store_for_files(files)
}

mod tests;
