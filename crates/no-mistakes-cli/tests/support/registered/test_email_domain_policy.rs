use crate::codebase::rules::test_email_domain_policy::*;
use crate::codebase::ts_source::SourceStore;
use std::path::PathBuf;

fn source_store_for_files(files: &[PathBuf]) -> std::sync::Arc<SourceStore> {
    crate::codebase::rules::source_store_for_files(files)
}

mod tests;
