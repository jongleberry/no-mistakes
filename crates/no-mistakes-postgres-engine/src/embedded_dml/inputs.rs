use crate::embedded::{EmbeddedSqlCall, EmbeddedSqlFileFacts};
use crate::fx::FxHashMap;
use std::path::Path;

/// Everything the projection reads from one file's embedded SQL facts.
///
/// The projection takes this instead of the file, so equal inputs give equal
/// results, and a field it starts to read joins the comparison.
#[derive(Clone, Copy, PartialEq)]
pub struct CallFactInputs<'a> {
    pub(super) path: &'a Path,
    pub(super) call_spans: &'a [(u32, u32)],
    pub(super) imported_call_lines: &'a FxHashMap<(u32, u32), Vec<u32>>,
    pub(super) calls: &'a [EmbeddedSqlCall],
}

impl<'a> From<&'a EmbeddedSqlFileFacts> for CallFactInputs<'a> {
    fn from(file: &'a EmbeddedSqlFileFacts) -> Self {
        Self {
            path: &file.path,
            call_spans: &file.call_spans,
            imported_call_lines: &file.imported_call_lines,
            calls: &file.calls,
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "inputs_tests.rs"]
mod tests;
