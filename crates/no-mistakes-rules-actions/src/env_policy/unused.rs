use serde_yaml::{Mapping, Value};
use std::collections::BTreeSet;
use std::sync::Arc;

mod expressions;
mod inherit;
mod mention;
mod python;
mod scan;
mod shell;

pub(crate) use inherit::inheriting;
pub(crate) use mention::mention;
pub(crate) use scan::scan_scope;

pub(crate) trait TrackedFiles {
    fn read(&self, path: &str) -> Option<Arc<str>>;
}

#[derive(Default)]
pub(crate) struct ScopeScan {
    pub(crate) readers: BTreeSet<String>,
    pub(crate) opaque: Vec<String>,
    /// Path and text of every tracked file the scan read.
    pub(crate) files: Vec<(String, Arc<str>)>,
    /// The script being read runs in a shell where `\` escapes no quote.
    pub(crate) literal_backslash: bool,
}

impl ScopeScan {
    pub(crate) fn reader(&mut self, name: String) {
        self.readers.insert(name);
    }

    pub(crate) fn hide(&mut self, detail: impl Into<String>) {
        let detail = detail.into();
        if !self.opaque.contains(&detail) {
            self.opaque.push(detail);
        }
    }
}

pub(crate) fn mapping_key<'a>(mapping: &'a Mapping, key: &str) -> Option<&'a Value> {
    mapping.get(Value::String(key.to_string()))
}
