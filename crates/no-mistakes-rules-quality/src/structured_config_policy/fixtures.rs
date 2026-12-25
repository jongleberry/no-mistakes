use super::{scan, value_assertions, Options, ValueAssertion};
use no_mistakes_rule_kernel::{finding::RuleFinding, source_access::RuleSources};
use std::{
    io,
    path::{Path, PathBuf},
    sync::Arc,
};

pub(super) struct Fixtures;

impl RuleSources for Fixtures {
    fn read_path(&self, path: &Path) -> Result<Arc<str>, Arc<io::Error>> {
        std::fs::read_to_string(path)
            .map(Into::into)
            .map_err(Arc::new)
    }
    fn read_source_path(&self, path: &Path) -> Result<Arc<str>, Arc<io::Error>> {
        std::fs::read(path)
            .map(|bytes| Arc::from(String::from_utf8_lossy(&bytes).as_ref()))
            .map_err(Arc::new)
    }
}

/// One assertion on a value that has no source text, so no line is known.
pub(super) fn assert_value(
    rel: &str,
    root: &serde_yaml::Value,
    assertion: &ValueAssertion,
) -> anyhow::Result<Vec<RuleFinding>> {
    value_assertions::assert_value(rel, root, assertion, &|_| None)
}

pub(super) fn config(yaml: &str) -> Options {
    serde_yaml::from_str(yaml).unwrap()
}

pub(super) fn check_with_files(
    root: &Path,
    options: &Options,
    files: &[PathBuf],
) -> anyhow::Result<Vec<RuleFinding>> {
    Ok(scan(root, options, files, files, &[], &Fixtures)?.findings)
}
