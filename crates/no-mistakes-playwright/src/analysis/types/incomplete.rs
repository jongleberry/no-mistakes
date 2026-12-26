use super::Analysis;
use no_mistakes_ts_facts::unread::IncompleteFile;
use serde::Serialize;

/// A report as printed: its own fields, then the files it could not use.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WithIncompleteFiles<'a, T: Serialize> {
    #[serde(flatten)]
    report: &'a T,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    next_config_warnings: &'a [String],
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    incomplete_files: &'a [IncompleteFile],
}

impl Analysis {
    pub fn named<'a, T: Serialize>(&'a self, report: &'a T) -> WithIncompleteFiles<'a, T> {
        WithIncompleteFiles {
            report,
            next_config_warnings: &self.next_config_warnings,
            incomplete_files: &self.incomplete_files,
        }
    }
}
