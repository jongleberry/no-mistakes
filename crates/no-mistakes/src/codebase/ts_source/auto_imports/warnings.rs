use super::SourceStore;
use crate::codebase::ts_source::relative_slash_path;
use crate::tests::Warning;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

#[derive(Default)]
pub(super) struct Warnings(BTreeSet<(PathBuf, String)>);
impl Warnings {
    pub(super) fn insert(&mut self, path: &Path, message: String) {
        self.0.insert((path.to_owned(), message));
    }

    pub(super) fn finish(self, root: &Path) -> Vec<Warning> {
        self.0
            .into_iter()
            .map(|(path, message)| Warning {
                r#type: "auto-import-declaration".into(),
                file: relative_slash_path(root, &path),
                message,
                line: None,
            })
            .collect()
    }
}

impl SourceStore {
    pub fn auto_import_warnings(&self) -> &[Warning] {
        self.auto_imports
            .get()
            .map_or(&[], |catalog| &catalog.warnings)
    }
}
