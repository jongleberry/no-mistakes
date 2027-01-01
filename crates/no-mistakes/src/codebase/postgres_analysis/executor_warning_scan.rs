use super::identifier_plan::SqlIdentifierScan;
use std::path::Path;

#[derive(Clone)]
#[doc(hidden)]
pub struct ExecutorWarningScan {
    #[doc(hidden)]
    pub scan: SqlIdentifierScan,
    #[doc(hidden)]
    pub label: String,
    #[doc(hidden)]
    pub import_specifier: String,
    #[doc(hidden)]
    pub omitted: Vec<String>,
    #[doc(hidden)]
    pub exclusions: Vec<String>,
}

impl ExecutorWarningScan {
    #[doc(hidden)]
    pub fn includes(&self, root: &Path, path: &Path) -> bool {
        self.scan.includes(root, path)
    }
}
