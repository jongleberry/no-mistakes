//! Match resolved SQL identifier sinks to cross-file registry mutations.
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "postgres-no-mutable-sql-registry";

#[derive(Eq, Ord, PartialEq, PartialOrd)]
pub struct MutatedExport {
    pub producer: PathBuf,
    pub exported: String,
    pub writer: PathBuf,
}

pub fn matching_writer<'a>(
    writes: &'a [MutatedExport],
    producer: &Path,
    exported: &str,
) -> Option<&'a Path> {
    writes
        .iter()
        .find(|write| write.producer == producer && write.exported == exported)
        .map(|write| write.writer.as_path())
}

pub fn message(name: &str, producer: &str, writer: &str) -> String {
    format!(
            "Cross-file write to exported registry `{name}` in {producer} ({writer}) reaches SQL identifier interpolation in this executor call. Member assignment after export is not a declared literal map. Consolidate the literal registry in {producer} and import it; const does not freeze members."
        )
}
